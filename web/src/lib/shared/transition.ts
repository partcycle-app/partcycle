import { wide } from '#lib/shared/wide.js';
import { tick } from 'svelte';
import type { onNavigate } from '$app/navigation';

type Navigation = Parameters<Parameters<typeof onNavigate>[0]>[0];

/*
 * Soft changes with the browser's view transitions: it fades from a picture of
 * the old screen to the new one. What moves how is in routes/layout.css.
 * Browsers without them change at once.
 */

function start(update: () => Promise<void>): ViewTransition {
	const transition = document.startViewTransition(update);
	// A newer change or a hidden tab skips the motion, which is fine.
	transition.ready.catch(() => undefined);
	transition.finished.catch(() => undefined);
	return transition;
}

function supported(): boolean {
	return 'startViewTransition' in document && document.visibilityState === 'visible';
}

/** Runs a change on the page, e.g. opening the pane, as a transition. */
export async function withTransition(update: () => Promise<void>): Promise<void> {
	if (!supported()) {
		await update();
		return;
	}
	await start(async () => {
		await update();
		await tick();
	}).updateCallbackDone;
}

/** Opens or closes a form in the pane (`ui/sheet.svelte`). Over a pane that is there, nothing moves. */
export function movePane(change: () => void): void {
	if (!wide.current || document.querySelector('aside[data-pane]') !== null) {
		change();
		return;
	}
	void withTransition(() => {
		change();
		return Promise.resolve();
	});
}

/** On wide screens the pages below the settings are a pane beside them: only that moves. */
function movesPane({ from, to }: Navigation): boolean {
	const settings = '/(app)/more';
	return (
		from?.route.id?.startsWith(settings) === true &&
		to?.route.id?.startsWith(settings) === true &&
		wide.current
	);
}

/** For `onNavigate`: the promise lets the new page in once the old one is captured. */
export function pageTransition(navigation: Navigation): Promise<void> | undefined {
	if (!supported() || navigation.from?.url.pathname === navigation.to?.url.pathname) {
		return undefined;
	}
	return new Promise((resolve) => {
		const root = document.documentElement;
		if (!movesPane(navigation)) {
			root.dataset.transition = 'page';
		}
		const transition = start(async () => {
			resolve();
			// A navigation that fails shows its own error page.
			await navigation.complete.catch(() => undefined);
		});
		void transition.finished
			.catch(() => undefined)
			.then(() => {
				delete root.dataset.transition;
			});
	});
}
