import { refreshAll } from '$app/navigation';
import type { Done } from '#lib/service.js';
import { showToast } from '#lib/toast.svelte.js';

/** Says what was saved, with Undo where the API can take it back. */
export function showDone({ message, undo }: Done): void {
	showToast(
		message,
		undo === undefined
			? undefined
			: {
					label: 'Undo',
					run: async () => {
						await undo();
						await refreshAll();
					}
				}
	);
}
