import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { sidebar } from '#lib/components/app/lazy.js';
import type { LayoutLoad } from './$types';

// Every screen in (app) needs a session; without one, go to sign-in.
export const load: LayoutLoad = async ({ fetch }) => {
	// Intervals.icu is the only provider so far.
	const [result, integrations] = await Promise.all([
		api.GET('/v1/users/me', { fetch }),
		// For "Sync" and the rows about it; no screen fails without them.
		api.GET('/v1/integrations', { fetch }),
		sidebar.ready()
	]);
	if (result.response.status === 401) {
		redirect(307, resolve('/sign-in'));
	}
	return { user: dataOrError(result), intervals: integrations.data?.[0] ?? null };
};
