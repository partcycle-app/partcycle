import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [rides, conflicts, bikes] = await Promise.all([
		api.GET('/v1/activities', { fetch, params: { query: { limit: 50 } } }),
		// Oldest first. Any beyond these move up as they get resolved.
		api.GET('/v1/activity-conflicts', { fetch, params: { query: { limit: 50 } } }),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		)
	]);
	if (rides.data === undefined) {
		const problem = problemOf(rides);
		error(500, problem.detail ?? problem.title);
	}
	if (conflicts.data === undefined) {
		const problem = problemOf(conflicts);
		error(500, problem.detail ?? problem.title);
	}
	return {
		rides: rides.data.items,
		next: rides.data.next_cursor ?? null,
		conflicts: conflicts.data.items,
		bikes
	};
};
