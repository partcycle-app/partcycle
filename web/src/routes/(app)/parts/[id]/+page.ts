import { error } from '@sveltejs/kit';
import { loadPartPage, PartLoadError } from '#lib/part-page.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const { user } = await parent();
	try {
		return await loadPartPage(fetch, params.id, user.unit_system, new Date());
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
