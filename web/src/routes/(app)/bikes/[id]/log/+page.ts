import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { loadProductNames } from '#lib/service/products.js';
import { wideLog } from '#lib/components/bikes/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [result, products] = await Promise.all([
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: 50 } }
		}),
		loadProductNames(fetch),
		wideLog.ready()
	]);
	const first = dataOrError(result);
	return { entries: first.items, next: first.next_cursor ?? null, products };
};
