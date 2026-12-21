import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [ride, bikes] = await Promise.all([
		api.GET('/v1/activities/{id}', { fetch, params: { path: { id: params.id } } }),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		)
	]);
	if (ride.data === undefined) {
		const problem = problemOf(ride);
		error(ride.response.status === 404 ? 404 : 500, problem.detail ?? problem.title);
	}
	return { ride: ride.data, bikes };
};
