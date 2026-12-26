import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { loadComponentTypes, loadRuleTemplates, loadRules } from '#lib/data.js';
import { buildOverview } from '#lib/bike.js';
import type { LayoutLoad } from './$types';

// The header, the drawing and the tabs share the bike with its parts.
export const load: LayoutLoad = async ({ fetch, params, parent }) => {
	const [{ user }, result, rules, types, templates] = await Promise.all([
		parent(),
		api.GET('/v1/bikes/{id}', { fetch, params: { path: { id: params.id } } }),
		// All of the user's rules: a handful per part, and one request instead of one per part.
		loadRules(fetch),
		// The slots of a bike and its wheels, to offer the ones without a part.
		loadComponentTypes(fetch),
		// To offer a rule for the parts without one.
		loadRuleTemplates(fetch)
	]);
	if (result.data !== undefined) {
		const bike = result.data;
		// Nothing comes up on a retired bike, and nothing can be mounted on it.
		const retired = (bike.retired_at ?? null) !== null;
		return {
			bike,
			overview: buildOverview(
				bike,
				retired ? [] : rules,
				user.unit_system,
				new Date(),
				retired ? [] : types,
				retired ? [] : templates
			)
		};
	}
	const problem = problemOf(result);
	error(problem.status === 404 ? 404 : 500, problem.detail ?? problem.title);
};
