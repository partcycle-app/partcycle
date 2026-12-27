import { error } from '@sveltejs/kit';
import { loadPartForm } from '#lib/parts/part-forms.js';
import { PartLoadError } from '#lib/parts/part-page.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent, url }) => {
	try {
		const form = await loadPartForm(
			fetch,
			{
				id: params.id,
				action: params.action,
				kind: url.searchParams.get('kind'),
				pushBack: url.searchParams.has('push'),
				isBike: url.searchParams.has('bike')
			},
			() => parent().then(({ user }) => user.unit_system)
		);
		return { form };
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
