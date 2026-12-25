import { refreshAll } from '$app/navigation';
import { showToast } from './toast.svelte.js';

/**
 * Things removed behind an Undo toast: the screens hide them until the
 * toast's step has run (see `commit` in toast.svelte.ts).
 */
/** Rides hidden while their delete waits behind an Undo toast. */
export const hiddenRides = $state<{ ids: string[] }>({ ids: [] });
/** Conflicts hidden while their resolution waits behind an Undo toast. */
export const hiddenConflicts = $state<{ ids: string[] }>({ ids: [] });
/** Log entries hidden while their delete waits, by the id of the service or measurement. */
export const hiddenEntries = $state<{ ids: string[] }>({ ids: [] });

export function hide(list: { ids: string[] }, id: string): void {
	list.ids = [...list.ids, id];
}

export function unhide(list: { ids: string[] }, id: string): void {
	list.ids = list.ids.filter((x) => x !== id);
}

/**
 * Takes the step a toast announced, then shows the lists as the server has
 * them. If it failed, `failure` says so: the thing is still there. Send the
 * request with `keepalive`, or leaving the page cancels it.
 */
export async function settle(
	list: { ids: string[] },
	id: string,
	request: () => Promise<{ response: Response }>,
	failure: string
): Promise<void> {
	let done = false;
	try {
		const { response } = await request();
		// 404: gone already, e.g. deleted on another device.
		done = response.ok || response.status === 404;
	} catch {
		// No connection.
	}
	if (!done) {
		unhide(list, id);
		showToast(failure);
	}
	// Else it stays hidden: a list may hold pages that do not load again.
	await refreshAll();
}
