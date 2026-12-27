import { api } from '#lib/api/client.js';
import { hiddenEntries, hide, settle, unhide } from '#lib/shared/hidden.svelte.js';
import { showToast } from '#lib/shared/toast.svelte.js';

/** Deletes a service or a measurement behind the Undo toast: the API cannot bring it back. */
export function removeEntry(kind: 'service' | 'measurement', id: string): void {
	hide(hiddenEntries, id);
	showToast(
		kind === 'service' ? 'Deleted service' : 'Deleted measurement',
		{
			label: 'Undo',
			run: () => {
				unhide(hiddenEntries, id);
			}
		},
		() => {
			const options = { params: { path: { id } }, keepalive: true };
			return settle(
				hiddenEntries,
				id,
				() =>
					kind === 'service'
						? api.DELETE('/v1/services/{id}', options)
						: api.DELETE('/v1/measurements/{id}', options),
				'The entry could not be deleted. It is back in the log.'
			);
		}
	);
}
