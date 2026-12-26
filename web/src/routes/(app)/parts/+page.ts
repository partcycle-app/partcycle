import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildStock } from '#lib/stock.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent }) => {
	const [{ user }, bikes, parts, rules, templates] = await Promise.all([
		parent(),
		// Parts stay on a retired bike, so its name is needed too.
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		),
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		// To offer a rule for the parts without one.
		allPages(() => api.GET('/v1/service-rule-templates', { fetch }))
	]);
	return { stock: buildStock(bikes, parts, rules, user.unit_system, new Date(), templates) };
};
