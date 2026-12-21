import { error } from '@sveltejs/kit';
import { loadPartLists, loadPartView, PartLoadError } from '#lib/part-page.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const { user } = await parent();
	try {
		return await loadPartView(fetch, params.id, user.unit_system, loadPartLists(fetch), new Date());
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
