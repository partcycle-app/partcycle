import { api } from '#lib/api/client.js';
import type { PageLoad } from './$types';

// Opened from the email's "remind me later" link: works with the link's
// token alone, signed in or not. Without a session, units fall back to metric.
export const load: PageLoad = async ({ fetch, params, url }) => {
	const token = url.searchParams.get('token') ?? undefined;
	const [me, notification] = await Promise.all([
		api.GET('/v1/users/me', { fetch }),
		api.GET('/v1/notifications/{id}', {
			fetch,
			params: { path: { id: params.id }, query: { token } }
		})
	]);
	return {
		id: params.id,
		token,
		user: me.data ?? null,
		notification: notification.data ?? null
	};
};
