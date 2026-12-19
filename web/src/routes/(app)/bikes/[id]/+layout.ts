import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import type { LayoutLoad } from './$types';

// The header (name, totals) and the tabs share the bike with its part tree.
export const load: LayoutLoad = async ({ fetch, params }) => {
	const result = await api.GET('/v1/bikes/{id}', { fetch, params: { path: { id: params.id } } });
	if (result.data !== undefined) {
		return { bike: result.data };
	}
	const problem = problemOf(result);
	error(problem.status === 404 ? 404 : 500, problem.detail ?? problem.title);
};
