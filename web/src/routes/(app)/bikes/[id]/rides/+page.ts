import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const result = await api.GET('/v1/activities', {
		fetch,
		params: { query: { bike_id: params.id, limit: 50 } }
	});
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(500, problem.detail ?? problem.title);
	}
	return { rides: result.data.items, next: result.data.next_cursor ?? null };
};
