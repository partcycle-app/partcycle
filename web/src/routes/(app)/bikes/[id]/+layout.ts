import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { wideBikeHeader } from '#lib/components/bikes/lazy.js';
import { loadComponentTypes, loadRuleTemplates, loadRules } from '#lib/shared/data.js';
import { buildOverview } from '#lib/bikes/bike.js';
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
		loadRuleTemplates(fetch),
		wideBikeHeader.ready()
	]);
	const bike = dataOrError(result);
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
};
