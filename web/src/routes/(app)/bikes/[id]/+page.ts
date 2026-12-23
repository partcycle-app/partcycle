import { api } from '#lib/api/client.js';
import { logPageSize } from '#lib/bike.js';
import { logEntry } from '#lib/part.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => {
	// The first page of the log, shown under the drawing on wide screens.
	const log = await api.GET('/v1/bikes/{id}/log', {
		fetch,
		params: { path: { id: params.id }, query: { limit: logPageSize } }
	});
	const now = new Date();
	return {
		// The log is a bonus here: without it the page still works.
		latest: (log.data?.items ?? []).map((entry) => logEntry(entry, params.id, now)),
		logNext: log.data?.next_cursor ?? null
	};
};
