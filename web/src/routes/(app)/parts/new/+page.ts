import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadAddPart } from '#lib/parts/mounting.js';
import { wide } from '#lib/shared/wide.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, url }) => {
	if (wide.current) {
		// The form opens in the pane beside the table, see `addFormOf`.
		const search = new URLSearchParams(url.searchParams);
		search.set('add', '');
		redirect(307, `${resolve('/(app)/parts')}?${search.toString()}`);
	}
	return { add: await loadAddPart(fetch) };
};
