import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { loadBikes } from '#lib/shared/data.js';
import { wideImport } from '#lib/components/imports/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [bikes, imports, limits] = await Promise.all([
		loadBikes(fetch),
		allPages(() => api.GET('/v1/strava-imports', { fetch })),
		api.GET('/v1/strava-imports/limits', { fetch }),
		wideImport.ready()
	]);
	// The Strava export uploaded last, unless it is applied or discarded.
	return {
		bikes,
		pendingImport: imports[0]?.id ?? null,
		// Only a hint: without it the server still refuses what is too large.
		maxExportBytes: limits.data?.max_bytes ?? null
	};
};
