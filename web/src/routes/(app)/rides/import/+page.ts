import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [bikes, imports] = await Promise.all([
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages(() => api.GET('/v1/strava-imports', { fetch }))
	]);
	// The Strava export uploaded last, unless it is applied or discarded.
	return { bikes, pendingImport: imports[0]?.id ?? null };
};
