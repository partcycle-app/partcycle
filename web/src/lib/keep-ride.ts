import { api } from './api/client.js';
import type { components } from './api/schema';
import { hiddenConflicts, hide, settle, unhide } from './hidden.svelte.js';
import { showToast } from './toast.svelte.js';

type ActivityConflict = components['schemas']['ActivityConflict'];

/**
 * Keeps one side of a ride that was recorded twice; the API call waits for
 * the Undo toast.
 */
export function keep(conflict: ActivityConflict, incoming: boolean, name: string): void {
	hide(hiddenConflicts, conflict.id);
	const id = conflict.id;
	showToast(
		`Kept ${name}`,
		{
			label: 'Undo',
			run: () => {
				unhide(hiddenConflicts, id);
			}
		},
		() => {
			const options = { params: { path: { id } }, keepalive: true };
			return settle(
				hiddenConflicts,
				id,
				() =>
					incoming
						? api.POST('/v1/activity-conflicts/{id}/accept', options)
						: api.DELETE('/v1/activity-conflicts/{id}', options),
				'Your choice could not be saved. The rides are still to resolve.'
			);
		}
	);
}
