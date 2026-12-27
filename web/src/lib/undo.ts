import { refreshAll } from '$app/navigation';
import { askToRemove } from './api/ask.js';
import type { Undo } from './service.js';
import { showToast, type Toast } from './toast.svelte.js';

/** The Undo of a toast. If it does not work, the next toast says so. */
export function undoAction(undo: Undo): NonNullable<Toast['action']> {
	return { label: 'Undo', run: () => takeBack(undo) };
}

async function takeBack(undo: Undo): Promise<void> {
	const again = { label: 'Try again', run: () => takeBack(undo) };
	const answer = await askToRemove(undo());
	if (!answer.ok) {
		const { status } = answer.problem;
		// What the server refuses, it refuses again.
		const worthIt = status === 0 || status >= 500 || status === 429;
		showToast(`Could not undo. ${answer.message}`, worthIt ? again : undefined);
		if (status === 0) {
			return;
		}
	}
	await refreshAll();
}
