import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { formQuery } from '#lib/parts/part-action.js';
import { loadPartForm } from '#lib/parts/part-forms.js';
import { PartLoadError } from '#lib/parts/part-page.js';
import { wide } from '#lib/shared/wide.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent, url }) => {
	const wanted = {
		id: params.id,
		action: params.action,
		kind: url.searchParams.get('kind'),
		pushBack: url.searchParams.has('push'),
		isBike: url.searchParams.has('bike')
	};
	if (wide.current) {
		// The form opens in the pane of the part or the bike, see `formOf`.
		const { id } = params;
		const page = wanted.isBike
			? resolve('/(app)/bikes/[id]', { id })
			: resolve('/(app)/parts/[id]', { id });
		redirect(307, `${page}?${formQuery(wanted)}`);
	}
	try {
		const form = await loadPartForm(fetch, wanted, () =>
			parent().then(({ user }) => user.unit_system)
		);
		return { form };
	} catch (e) {
		if (e instanceof PartLoadError) {
			error(e.status === 404 ? 404 : 500, e.message);
		}
		throw e;
	}
};
