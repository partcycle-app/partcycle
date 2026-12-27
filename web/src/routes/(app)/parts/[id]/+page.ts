import { error } from '@sveltejs/kit';
import { loadPartPage, PartLoadError } from '#lib/parts/part-page.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const units = parent().then(({ user }) => user.unit_system);
	try {
		return await loadPartPage(fetch, params.id, units, new Date());
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
