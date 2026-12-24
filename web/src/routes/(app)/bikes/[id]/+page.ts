import { api } from '#lib/api/client.js';
import { logEntry } from '#lib/part.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	// Next to the drawing where there is room. Both are a bonus here: without
	// them the page still works.
	const [log, rides] = await Promise.all([
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: 20 } }
		}),
		api.GET('/v1/activities', { fetch, params: { query: { bike_id: params.id, limit: 1 } } })
	]);
	const now = new Date();
	const entries = log.data?.items ?? [];
	const service = entries.find((entry) => entry.kind === 'service');
	const ride = rides.data?.items[0];
	return {
		latest: entries.slice(0, 5).map((entry) => logEntry(entry, params.id, now)),
		lastService: service === undefined ? null : new Date(service.at),
		lastRide: ride === undefined ? null : { at: new Date(ride.started_at), distance: ride.distance }
	};
};
