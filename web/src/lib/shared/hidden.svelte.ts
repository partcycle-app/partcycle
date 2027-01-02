import { refreshAll } from '$app/navigation';
import { askToRemove, type Result } from '#lib/api/ask.js';
import { showToast } from './toast.svelte.js';

/**
 * Things removed behind an Undo toast: the screens hide them until the
 * toast's step has run (see `commit` in toast.svelte.ts).
 */
/** Rides hidden while their delete waits behind an Undo toast. */
export const hiddenRides = $state<{ ids: string[] }>({ ids: [] });
/** Conflicts hidden while their resolution waits behind an Undo toast. */
export const hiddenConflicts = $state<{ ids: string[] }>({ ids: [] });
/** Rides that gave way to another recording of the same ride, with the id of that one. */
export const replacedRides = $state<{ by: Record<string, string> }>({ by: {} });
/** Log entries hidden while their delete waits, by the id of the service or measurement. */
export const hiddenEntries = $state<{ ids: string[] }>({ ids: [] });
/** Service rules hidden while their delete waits; `loadRules` leaves them out. */
export const hiddenRules = $state<{ ids: string[] }>({ ids: [] });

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
	request: () => Promise<Result>,
	failure: string
): Promise<void> {
	const answer = await askToRemove(request());
	if (!answer.ok) {
		unhide(list, id);
		showToast(failure);
	}
	// Else it stays hidden: a list may hold pages that do not load again.
	await refreshAll();
}
