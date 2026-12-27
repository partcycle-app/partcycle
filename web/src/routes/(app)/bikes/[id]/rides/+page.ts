import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { loadBikes } from '#lib/shared/data.js';
import { startOfLastMonth } from '#lib/rides/rides.js';
import { wideBikeRides } from '#lib/components/rides/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	const from = startOfLastMonth(new Date()).toISOString();
	const [result, recent, bikes] = await Promise.all([
		api.GET('/v1/activities', {
			fetch,
			params: { query: { bike_id: params.id, limit: 50 } }
		}),
		// For the sums of this month and the last above the table.
		allPages((cursor) =>
			api.GET('/v1/activities', {
				fetch,
				params: { query: { bike_id: params.id, from, limit: 200, cursor } }
			})
		),
		// A ride can go to another bike; this one may be retired.
		loadBikes(fetch),
		wideBikeRides.ready()
	]);
	const first = dataOrError(result);
	return { rides: first.items, next: first.next_cursor ?? null, recent, bikes };
};
