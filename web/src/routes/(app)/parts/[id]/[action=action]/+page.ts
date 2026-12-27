import { error } from '@sveltejs/kit';
import { loadPartAction } from '#lib/parts/part-action.js';
import { PartLoadError } from '#lib/parts/part-page.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent, url }) => {
	const units = parent().then(({ user }) => user.unit_system);
	try {
		return await loadPartAction(
			fetch,
			params.id,
			params.action,
			url.searchParams.get('kind'),
			units,
			url.searchParams.has('push'),
			url.searchParams.has('bike')
		);
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
