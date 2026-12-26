import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { startOfLastMonth } from '#lib/rides.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const from = startOfLastMonth(new Date()).toISOString();
	const [result, recent, bikes] = await Promise.all([
		api.GET('/v1/activities', {
			fetch,
			params: { query: { bike_id: params.id, limit: 50 } }
		}),
		// For the sums of this month and the last above the table.
		allPages((cursor) =>
			api.GET('/v1/activities', {
				fetch,
				params: { query: { bike_id: params.id, from, limit: 200, cursor } }
			})
		),
		// A ride can go to another bike; this one may be retired.
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		)
	]);
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(500, problem.detail ?? problem.title);
	}
	return { rides: result.data.items, next: result.data.next_cursor ?? null, recent, bikes };
};
