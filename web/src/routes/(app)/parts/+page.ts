import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildStock } from '#lib/stock.js';
import { isWide } from '#lib/wide.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent, url }) => {
	const part = url.searchParams.get('part');
	if (part !== null && part !== '' && !isWide()) {
		// An address from a wide screen: without the pane, the part has a page of its own.
		redirect(307, resolve('/(app)/parts/[id]', { id: part }));
	}
	if (url.searchParams.has('add') && !isWide()) {
		const search = new URLSearchParams(url.searchParams);
		search.delete('add');
		redirect(307, `${resolve('/(app)/parts/new')}?${search.toString()}`);
	}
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
