import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const bikes = await allPages((cursor) =>
		api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
	);
	return { bikes };
};
