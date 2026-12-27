import { goto, type AfterNavigate } from '$app/navigation';

/*
 * The arrow at the top of a page leads to the page that was really there
 * before, like the browser's own way back: from a ride to the rides of the
 * bike it was opened from, not always to all rides. Only a page that was opened
 * directly, e.g. from an email, leads to the page above it.
 */

/** Addresses in the browser's history, oldest first, and which one is shown. */
export interface Trail {
	urls: string[];
	at: number;
}

/** For browsers without the Navigation API: what is known since the app was loaded. */
let followed: Trail = { urls: [], at: 0 };

/** The trail after a navigation. Where it is not clear, it is rather too short than wrong. */
export function follow(
	trail: Trail,
	{ type, delta = 0, url }: { type: AfterNavigate['type']; delta?: number; url: string }
): Trail {
	if (type === 'popstate') {
		const at = trail.at + delta;
		return trail.urls[at] === url ? { urls: trail.urls, at } : { urls: [url], at: 0 };
	}
	if (type === 'link' && trail.urls[trail.at] !== url) {
		return { urls: [...trail.urls.slice(0, trail.at + 1), url], at: trail.at + 1 };
	}
	// `goto` does not say whether it added an entry or replaced the current one.
	return { urls: [...trail.urls.slice(0, trail.at), url], at: trail.at };
}

/** Whether a link took the place of the page it was on. */
function replaces(navigation: AfterNavigate): boolean {
	return (
		navigation.type === 'link' &&
		navigation.event.target instanceof Element &&
		navigation.event.target.closest('[data-sveltekit-replacestate]') !== null
	);
}

/** For `afterNavigate` of the whole app. */
export function followNavigation(navigation: AfterNavigate): void {
	if (navigation.to !== null) {
		followed = follow(followed, {
			type: replaces(navigation) ? 'goto' : navigation.type,
			delta: navigation.type === 'popstate' ? navigation.delta : 0,
			url: navigation.to.url.href
		});
	}
}

/** With `loaded`, pages that the browser would load anew count as unknown. */
function currentTrail(loaded: boolean): Trail {
	if (!('navigation' in window) || window.navigation.currentEntry === null) {
		return followed;
	}
	// Only pages of this app: the list ends where another site was in between.
	return {
		urls: window.navigation
			.entries()
			.map((entry) => (loaded && !entry.sameDocument ? '' : (entry.url ?? ''))),
		at: window.navigation.currentEntry.index
	};
}

/**
 * Steps to the last page before this one, 0 if there is none. Entries of the
 * same address (something opened on the page) do not count, nor do pages at or
 * below `leaving`.
 */
export function stepsBack({ urls, at }: Trail, leaving?: string): number {
	const here = urls[at];
	for (let i = at - 1; i >= 0; i--) {
		const url = urls[i];
		if (url === undefined || url === '') {
			return 0;
		}
		const { pathname } = new URL(url);
		const left =
			leaving !== undefined && (pathname === leaving || pathname.startsWith(`${leaving}/`));
		if (url !== here && !left) {
			return at - i;
		}
	}
	return 0;
}

async function leave(trail: Trail, href: string, leaving?: string): Promise<void> {
	const steps = stepsBack(trail, leaving);
	if (steps > 0) {
		history.go(-steps);
		return;
	}
	// Replaced, or the page above would lead back here.
	// eslint-disable-next-line svelte/no-navigation-without-resolve -- the page resolve()s it
	await goto(href, { replace: true });
}

/**
 * Once something is done on a page: back to the page before, or to `href` if
 * there is none. Never loads the app anew, as its toast with "Undo" would be lost.
 * `leaving` is the address of something with several pages, e.g. the tabs of a
 * bike: all of them are skipped.
 */
export async function goBack(href: string, leaving?: string): Promise<void> {
	await leave(currentTrail(true), href, leaving);
}

/**
 * For the click on a link to `href` that goes back to the page before, with
 * `leaving` as in `goBack`. A new tab still opens `href`.
 */
export function backOnClick(href: string, leaving?: string): (event: MouseEvent) => void {
	return (event) => {
		if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
			return;
		}
		event.preventDefault();
		void leave(currentTrail(false), href, leaving);
	};
}
