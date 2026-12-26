import type { Done } from '#lib/service.js';
import { showToast } from '#lib/toast.svelte.js';
import { undoAction } from '#lib/undo.js';

/** Says what was saved, with Undo where the API can take it back. */
export function showDone({ message, undo }: Done): void {
	showToast(message, undo === undefined ? undefined : undoAction(undo));
}
