import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { loadBikes } from '#lib/shared/data.js';
import { wide } from '#lib/shared/wide.js';
import { wideRides } from '#lib/components/rides/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, url }) => {
	const ride = url.searchParams.get('ride');
	if (ride !== null && ride !== '' && !wide.current) {
		// An address from a wide screen: without the pane, the ride has a page of its own.
		redirect(307, resolve('/(app)/rides/[id]', { id: ride }));
	}
	const [rides, conflicts, bikes] = await Promise.all([
		api.GET('/v1/activities', { fetch, params: { query: { limit: 50 } } }),
		// Oldest first. Any beyond these move up as they get resolved.
		api.GET('/v1/activity-conflicts', { fetch, params: { query: { limit: 50 } } }),
		loadBikes(fetch),
		wideRides.ready()
	]);
	const first = dataOrError(rides);
	return {
		rides: first.items,
		next: first.next_cursor ?? null,
		conflicts: dataOrError(conflicts).items,
		bikes
	};
};
