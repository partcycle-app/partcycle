import { api } from '#lib/api/client.js';
import type { PageLoad } from './$types';

// Opened from an email's "Unsubscribe" link: works with the link's token
// alone, signed in or not.
export const load: PageLoad = async ({ fetch, params, url }) => {
	const token = url.searchParams.get('token') ?? '';
	const notification = await api.GET('/v1/notifications/{id}', {
		fetch,
		params: { path: { id: params.id }, query: { token } }
	});
	return { id: params.id, token, kind: notification.data?.content.kind ?? null };
};
