import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import {
	loadCatalog,
	loadComponentTypes,
	loadGenericBuilds,
	loadRuleTemplates,
	loadRules
} from '#lib/shared/data.js';
import { wideSetup } from '#lib/components/bikes/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const [result, builds, types, templates, rules, catalog] = await Promise.all([
		api.GET('/v1/bikes/{id}', { fetch, params: { path: { id: params.id } } }),
		loadGenericBuilds(fetch),
		loadComponentTypes(fetch),
		loadRuleTemplates(fetch),
		loadRules(fetch),
		loadCatalog(fetch),
		wideSetup.ready()
	]);
	const bike = dataOrError(result);
	// What the bike itself is reminded of already is not suggested again.
	const known = new Set(rules.filter((r) => r.component_id === bike.id).map((r) => r.kind));
	return {
		bike,
		builds,
		types,
		catalog,
		templates: templates.filter((t) => t.component_type !== 'bike' || !known.has(t.kind))
	};
};
