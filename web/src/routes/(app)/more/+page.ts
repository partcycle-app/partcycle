import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const result = await api.GET('/v1/users/me/notification-settings', { fetch });
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(result.response.status, problem.detail ?? problem.title);
	}
	return { notifications: result.data };
};
