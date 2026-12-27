import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { loadBikes, loadParts, loadRuleTemplates, loadRules } from '#lib/shared/data.js';
import { buildStock } from '#lib/parts/stock.js';
import { wide } from '#lib/shared/wide.js';
import { partsWithPane } from '#lib/components/parts/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, parent, url }) => {
	const part = url.searchParams.get('part');
	if (part !== null && part !== '' && !wide.current) {
		// An address from a wide screen: without the pane, the part has a page of its own.
		redirect(307, resolve('/(app)/parts/[id]', { id: part }));
	}
	if (url.searchParams.has('add') && !wide.current) {
		const search = new URLSearchParams(url.searchParams);
		search.delete('add');
		redirect(307, `${resolve('/(app)/parts/new')}?${search.toString()}`);
	}
	const [{ user }, bikes, parts, rules, templates] = await Promise.all([
		parent(),
		// Parts stay on a retired bike, so its name is needed too.
		loadBikes(fetch),
		loadParts(fetch),
		loadRules(fetch),
		// To offer a rule for the parts without one.
		loadRuleTemplates(fetch),
		partsWithPane.ready()
	]);
	return { stock: buildStock(bikes, parts, rules, user.unit_system, new Date(), templates) };
};
