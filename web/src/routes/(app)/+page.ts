import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildGarage } from '#lib/garage.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent }) => {
	const [{ user }, bikes, parts, rules, conflicts] = await Promise.all([
		parent(),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { limit: 200, cursor } } })
		),
		// Not paginated: a user has a handful of rules per part.
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		api.GET('/v1/activity-conflicts', { fetch, params: { query: { limit: 200 } } })
	]);
	if (conflicts.data === undefined) {
		const problem = problemOf(conflicts);
		error(conflicts.response.status, problem.detail ?? problem.title);
	}
	return {
		garage: buildGarage(bikes, parts, rules, user.unit_system, new Date()),
		conflicts: {
			count: conflicts.data.items.length,
			more: conflicts.data.next_cursor !== null && conflicts.data.next_cursor !== undefined
		}
	};
};
