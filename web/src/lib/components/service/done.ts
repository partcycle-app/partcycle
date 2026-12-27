import { type Done, undoAction } from '#lib/shared/undo.js';
import { showToast } from '#lib/shared/toast.svelte.js';

/** Says what was saved, with Undo where the API can take it back. */
export function showDone({ message, undo }: Done): void {
	showToast(message, undo === undefined ? undefined : undoAction(undo));
}
