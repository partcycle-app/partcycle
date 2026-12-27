import { error } from '@sveltejs/kit';
import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { loadBikes } from '#lib/shared/data.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [integrations, bikes] = await Promise.all([
		// Again, not the layout's: rides may have arrived since the app was opened.
		api.GET('/v1/integrations', { fetch }),
		loadBikes(fetch)
	]);
	// Intervals.icu is the only provider so far.
	const [integration] = dataOrError(integrations);
	if (integration === undefined) {
		error(500, 'No provider');
	}
	return { integration, bikes };
};
