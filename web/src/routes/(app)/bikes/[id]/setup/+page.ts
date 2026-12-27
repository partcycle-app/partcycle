import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { loadComponentTypes, loadGenericBuilds, loadRuleTemplates, loadRules } from '#lib/data.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [result, builds, types, templates, rules] = await Promise.all([
		api.GET('/v1/bikes/{id}', { fetch, params: { path: { id: params.id } } }),
		loadGenericBuilds(fetch),
		loadComponentTypes(fetch),
		loadRuleTemplates(fetch),
		loadRules(fetch)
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
		builds,
		types,
		templates: templates.filter((t) => t.component_type !== 'bike' || !known.has(t.kind))
	};
};
