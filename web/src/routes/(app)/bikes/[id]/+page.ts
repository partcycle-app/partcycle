import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { api } from '#lib/api/client.js';
import { logEntry } from '#lib/parts/history.js';
import { loadProductNames, type ProductNames } from '#lib/service/products.js';
import { wide } from '#lib/shared/wide.js';
import { wideParts } from '#lib/components/bikes/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, url }) => {
	const part = url.searchParams.get('part');
	if (part !== null && part !== '' && !wide.current) {
		// An address from a wide screen: without the pane, the part has a page of its own.
		redirect(307, resolve('/(app)/parts/[id]', { id: part }));
	}
	// Next to the drawing where there is room. All of it is a bonus here: without
	// it the page still works.
	const [log, rides, products] = await Promise.all([
		api.GET('/v1/bikes/{id}/log', {
			fetch,
			params: { path: { id: params.id }, query: { limit: 20 } }
		}),
		api.GET('/v1/activities', { fetch, params: { query: { bike_id: params.id, limit: 1 } } }),
		loadProductNames(fetch).catch((): ProductNames => new Map()),
		wideParts.ready()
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
