import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { api, problemOf } from '#lib/api/client.js';
import type { LayoutLoad } from './$types';

// Every screen in (app) needs a session; without one, go to sign-in.
export const load: LayoutLoad = async ({ fetch }) => {
	const result = await api.GET('/v1/users/me', { fetch });
	if (result.data !== undefined) {
		return { user: result.data };
	}
	if (result.response.status === 401) {
		redirect(307, resolve('/sign-in'));
	}
	const problem = problemOf(result);
	error(result.response.status, problem.detail ?? problem.title);
};
