import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildNextUp } from '#lib/bike.js';
import { buildGarage } from '#lib/garage.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent }) => {
	const [{ user }, allBikes, parts, rules, conflicts, toResolve, rides] = await Promise.all([
		parent(),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { limit: 200, cursor } } })
		),
		// Not paginated: a user has a handful of rules per part.
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		// Only the first is shown; the others follow while its Undo toast is open.
		api.GET('/v1/activity-conflicts', { fetch, params: { query: { limit: 5 } } }),
		api.GET('/v1/activity-conflicts/count', { fetch }),
		// A bonus on wide screens: without them the page still works.
		api.GET('/v1/activities', { fetch, params: { query: { limit: 5 } } })
	]);
	if (conflicts.data === undefined) {
		const problem = problemOf(conflicts);
		error(conflicts.response.status, problem.detail ?? problem.title);
	}
	if (toResolve.data === undefined) {
		const problem = problemOf(toResolve);
		error(toResolve.response.status, problem.detail ?? problem.title);
	}
	const now = new Date();
	const bikes = allBikes.filter((bike) => (bike.retired_at ?? null) === null);
	return {
		garage: buildGarage(bikes, parts, rules, user.unit_system, now),
		nextUp: buildNextUp(bikes, parts, rules, user.unit_system, now),
		retired: allBikes.filter((bike) => (bike.retired_at ?? null) !== null),
		distance: bikes.reduce((sum, bike) => sum + bike.usage.distance, 0),
		rides: rides.data?.items ?? [],
		conflicts: {
			items: conflicts.data.items,
			count: toResolve.data.count
		}
	};
};
