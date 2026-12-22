/**
 * Things removed behind an Undo toast: the screens hide them until the
 * toast's step has run (see `commit` in toast.svelte.ts).
 */
/** Rides hidden while their delete waits behind an Undo toast. */
export const hiddenRides = $state<{ ids: string[] }>({ ids: [] });
/** Conflicts hidden while their resolution waits behind an Undo toast. */
export const hiddenConflicts = $state<{ ids: string[] }>({ ids: [] });

export function hide(list: { ids: string[] }, id: string): void {
	list.ids = [...list.ids, id];
}

export function unhide(list: { ids: string[] }, id: string): void {
	list.ids = list.ids.filter((x) => x !== id);
}
