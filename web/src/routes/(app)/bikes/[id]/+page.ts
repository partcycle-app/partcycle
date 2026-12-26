import { api } from '#lib/api/client.js';
import { logEntry } from '#lib/part.js';
import { loadProductNames, type ProductNames } from '#lib/products.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	// Next to the drawing where there is room. All of it is a bonus here: without
	// it the page still works.
	const [log, rides, products] = await Promise.all([
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: 20 } }
		}),
		api.GET('/v1/activities', { fetch, params: { query: { bike_id: params.id, limit: 1 } } }),
		loadProductNames(fetch).catch((): ProductNames => new Map())
	]);
	const now = new Date();
	const entries = log.data?.items ?? [];
	const service = entries.find((entry) => entry.kind === 'service');
	const ride = rides.data?.items[0];
	return {
		latest: entries.slice(0, 5).map((entry) => logEntry(entry, params.id, products, now)),
		lastService: service === undefined ? null : new Date(service.at),
		lastRide: ride === undefined ? null : { at: new Date(ride.started_at), distance: ride.distance }
	};
};
