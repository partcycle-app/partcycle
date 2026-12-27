import { refreshAll } from '$app/navigation';
import { askToRemove } from '#lib/api/ask.js';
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

/** Takes a change back; resolves with the answer of the API. */
export type Undo = () => Promise<{ error?: unknown; response: Response }>;

/**
 * For an Undo that removes several things: the answer that counts, the first
 * that failed, else any. Gone already is just as good.
 */
export async function removeAll(requests: ReturnType<Undo>[]): ReturnType<Undo> {
	const results = await Promise.all(requests);
	const failed = results.find(({ response }) => !response.ok && response.status !== 404);
	const answer = failed ?? results[0];
	if (answer === undefined) {
		throw new Error('Nothing to remove');
	}
	return answer;
}

/** What a sheet hands back after saving: the toast to show and its undo. */
export interface Done {
	message: string;
	undo?: Undo | undefined;
	/** The part itself was deleted; there is nothing to go back to. */
	gone?: boolean;
	/** The part that took the place of the old one. */
	part?: string;
}
