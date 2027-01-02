import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import { hiddenConflicts, hide, replacedRides, settle, unhide } from '#lib/shared/hidden.svelte.js';
import { showToast } from '#lib/shared/toast.svelte.js';

type ActivityConflict = components['schemas']['ActivityConflict'];

/** Takes the new ride; what shows one of the old ones goes on with it (`replacedRides`). */
async function accept({ id, existing }: ActivityConflict) {
	const answer = await api.POST('/v1/activity-conflicts/{id}/accept', {
		params: { path: { id } },
		keepalive: true
	});
	const ride = answer.data;
	if (ride !== undefined) {
		for (const old of existing) {
			replacedRides.by[old.id] = ride.id;
		}
	}
	return answer;
}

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
		() =>
			settle(
				hiddenConflicts,
				id,
				() =>
					incoming
						? accept(conflict)
						: api.DELETE('/v1/activity-conflicts/{id}', {
								params: { path: { id } },
								keepalive: true
							}),
				'Your choice could not be saved. The rides are still to resolve.'
			)
	);
}
