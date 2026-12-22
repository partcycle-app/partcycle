import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildOverview, logPageSize } from '#lib/bike.js';
import { logEntry } from '#lib/part.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const [{ bike, user }, rules, log] = await Promise.all([
		parent(),
		// All of the user's rules: a handful per part, and one request instead of one per part.
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		// The first page of the log, shown under the drawing on wide screens.
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: logPageSize } }
		})
	]);
	const now = new Date();
	return {
		overview: buildOverview(bike, rules, user.unit_system, now),
		// The log is a bonus here: without it the overview still works.
		latest: (log.data?.items ?? []).map((entry) => logEntry(entry, params.id, now)),
		logNext: log.data?.next_cursor ?? null
	};
};
