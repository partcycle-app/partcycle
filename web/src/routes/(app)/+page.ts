import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { active, countConflicts, loadBikes, loadParts, loadRules } from '#lib/shared/data.js';
import { buildNextUp } from '#lib/bikes/bike.js';
import { buildGarage } from '#lib/bikes/garage.js';
import { wideGarage } from '#lib/components/garage/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent }) => {
	const [{ user }, allBikes, parts, rules, conflicts, toResolve, rides] = await Promise.all([
		parent(),
		loadBikes(fetch),
		loadParts(fetch).then(active),
		loadRules(fetch),
		// Only the first is shown; the others follow while its Undo toast is open.
		api.GET('/v1/activity-conflicts', { fetch, params: { query: { limit: 5 } } }),
		countConflicts(fetch),
		// A bonus on wide screens: without them the page still works.
		api.GET('/v1/activities', { fetch, params: { query: { limit: 5 } } }),
		wideGarage.ready()
	]);
	const now = new Date();
	const bikes = allBikes.filter((bike) => (bike.retired_at ?? null) === null);
	return {
		garage: buildGarage(bikes, parts, rules, user.unit_system, now),
		nextUp: buildNextUp(bikes, parts, rules, user.unit_system, now),
		retired: allBikes.filter((bike) => (bike.retired_at ?? null) !== null),
		distance: bikes.reduce((sum, bike) => sum + bike.usage.distance, 0),
		rides: rides.data?.items ?? [],
		conflicts: {
			items: dataOrError(conflicts).items,
			count: toResolve
		}
	};
};
