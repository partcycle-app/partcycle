import { refreshAll } from '$app/navigation';
import { offline, problemOf } from './api/client.js';
import type { Undo } from './service.js';
import { showToast, type Toast } from './toast.svelte.js';

/** The Undo of a toast. If it does not work, the next toast says so. */
export function undoAction(undo: Undo): NonNullable<Toast['action']> {
	return { label: 'Undo', run: () => takeBack(undo) };
}

async function takeBack(undo: Undo): Promise<void> {
	const again = { label: 'Try again', run: () => takeBack(undo) };
	let result;
	try {
		result = await undo();
	} catch {
		showToast(`Could not undo. ${offline.detail ?? offline.title}`, again);
		return;
	}
	const { ok, status } = result.response;
	// 404: gone already, e.g. taken back on another device.
	if (!ok && status !== 404) {
		const problem = problemOf(result);
		showToast(
			`Could not undo. ${problem.detail ?? problem.title}`,
			// What the server refuses, it refuses again.
			status >= 500 || status === 429 ? again : undefined
		);
	}
	await refreshAll();
}
