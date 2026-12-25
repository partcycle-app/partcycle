import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { api, problemOf } from '#lib/api/client.js';
import type { LayoutLoad } from './$types';

// Every screen in (app) needs a session; without one, go to sign-in.
export const load: LayoutLoad = async ({ fetch }) => {
	// Intervals.icu is the only provider so far.
	const [result, integrations] = await Promise.all([
		api.GET('/v1/users/me', { fetch }),
		// For "Sync" and the rows about it; no screen fails without them.
		api.GET('/v1/integrations', { fetch })
	]);
	if (result.data !== undefined) {
		return {
			user: result.data,
			intervals: integrations.data?.[0] ?? null
		};
	}
	if (result.response.status === 401) {
		redirect(307, resolve('/sign-in'));
	}
	const problem = problemOf(result);
	error(result.response.status, problem.detail ?? problem.title);
};
