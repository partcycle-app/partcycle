import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = async ({ fetch }) => {
	const result = await api.GET('/v1/users/me/notification-settings', { fetch });
	return { notifications: dataOrError(result) };
};
