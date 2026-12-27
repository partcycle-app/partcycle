import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { loadBikes } from '#lib/data.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [integrations, bikes] = await Promise.all([
		// Again, not the layout's: rides may have arrived since the app was opened.
		api.GET('/v1/integrations', { fetch }),
		loadBikes(fetch)
	]);
	// Intervals.icu is the only provider so far.
	const integration = integrations.data?.[0];
	if (integration === undefined) {
		const problem = problemOf(integrations);
		error(integrations.response.ok ? 500 : integrations.response.status, problem.title);
	}
	return { integration, bikes };
};
