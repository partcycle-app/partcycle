import { refreshAll } from '$app/navigation';
import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import { hiddenRules, hide, settle, unhide } from '#lib/shared/hidden.svelte.js';
import { showToast } from '#lib/shared/toast.svelte.js';
import { ruleAction } from './status.js';

type ServiceRule = components['schemas']['ServiceRule'];

/**
 * Removes a reminder behind the Undo toast. A new rule would not be the same:
 * it takes today's guidance, forgets the user's own interval and that they
 * were reminded already. So the rule stays until the toast is gone.
 */
export async function removeRule({ id, kind }: Pick<ServiceRule, 'id' | 'kind'>): Promise<void> {
	hide(hiddenRules, id);
	showToast(
		`Reminder removed: ${ruleAction(kind).toLowerCase()}`,
		{
			label: 'Undo',
			run: () => {
				unhide(hiddenRules, id);
				return refreshAll();
			}
		},
		() =>
			settle(
				hiddenRules,
				id,
				() => api.DELETE('/v1/service-rules/{id}', { params: { path: { id } }, keepalive: true }),
				'The reminder could not be removed. It is still there.'
			)
	);
	// The lists leave it out (see `loadRules`), and what they tell with it.
	await refreshAll();
}
