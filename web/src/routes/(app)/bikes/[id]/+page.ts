import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildOverview } from '#lib/bike.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent }) => {
	const [{ bike, user }, rules] = await Promise.all([
		parent(),
		// All of the user's rules: a handful per part, and one request instead of one per part.
		allPages(() => api.GET('/v1/service-rules', { fetch }))
	]);
	return { overview: buildOverview(bike, rules, user.unit_system, new Date()) };
};
