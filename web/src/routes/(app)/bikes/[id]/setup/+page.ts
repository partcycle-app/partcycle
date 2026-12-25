import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [result, builds, types, templates, rules] = await Promise.all([
		api.GET('/v1/bikes/{id}', { fetch, params: { path: { id: params.id } } }),
		allPages(() => api.GET('/v1/catalog/builds', { fetch })),
		allPages(() => api.GET('/v1/component-types', { fetch })),
		allPages(() => api.GET('/v1/service-rule-templates', { fetch })),
		allPages(() => api.GET('/v1/service-rules', { fetch }))
	]);
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(problem.status === 404 ? 404 : 500, problem.detail ?? problem.title);
	}
	const bike = result.data;
	// What the bike itself is reminded of already is not suggested again.
	const known = new Set(rules.filter((r) => r.component_id === bike.id).map((r) => r.kind));
	return {
		bike,
		builds: builds.filter((build) => build.generic),
		types,
		templates: templates.filter((t) => t.component_type !== 'bike' || !known.has(t.kind))
	};
};
