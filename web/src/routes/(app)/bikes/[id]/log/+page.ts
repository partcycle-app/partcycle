import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { loadProductNames } from '#lib/products.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [result, products] = await Promise.all([
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: 50 } }
		}),
		loadProductNames(fetch)
	]);
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(500, problem.detail ?? problem.title);
	}
	return { entries: result.data.items, next: result.data.next_cursor ?? null, products };
};
