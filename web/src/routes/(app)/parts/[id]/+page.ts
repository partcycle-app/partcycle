import { error } from '@sveltejs/kit';
import { loadPartPage, PartLoadError } from '#lib/parts/part-page.js';
import { widePart } from '#lib/components/parts/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const units = parent().then(({ user }) => user.unit_system);
	try {
		const [view] = await Promise.all([
			loadPartPage(fetch, params.id, units, new Date()),
			widePart.ready()
		]);
		return view;
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
