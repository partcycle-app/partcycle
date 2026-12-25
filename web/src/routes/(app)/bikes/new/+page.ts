import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [builds, types, templates, bikes] = await Promise.all([
		allPages(() => api.GET('/v1/catalog/builds', { fetch })),
		// Which kinds a part's subtype takes, for the suggested rules.
		allPages(() => api.GET('/v1/component-types', { fetch })),
		allPages(() => api.GET('/v1/service-rule-templates', { fetch })),
		allPages((cursor) => api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } }))
	]);
	return {
		// Generic builds stand for a kind of bike: one card per type.
		builds: builds.filter((build) => build.generic),
		types,
		templates,
		firstBike: bikes.length === 0
	};
};
