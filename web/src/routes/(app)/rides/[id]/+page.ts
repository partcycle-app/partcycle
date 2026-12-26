import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { loadRideView, RideLoadError } from '#lib/ride-page.js';
import { isWide } from '#lib/wide.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	if (isWide()) {
		// Beside the table of all rides, as if it was picked there.
		redirect(307, `${resolve('/(app)/rides')}?ride=${encodeURIComponent(params.id)}`);
	}
	const [view, bikes] = await Promise.all([
		loadRideView(fetch, params.id).catch((failure: unknown) => {
			if (failure instanceof RideLoadError) {
				error(failure.status === 404 ? 404 : 500, failure.message);
			}
			throw failure;
		}),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		)
	]);
	return { ...view, bikes };
};
