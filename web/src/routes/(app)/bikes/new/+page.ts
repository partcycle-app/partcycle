import {
	active,
	loadBikes,
	loadCatalog,
	loadComponentTypes,
	loadGenericBuilds,
	loadRuleTemplates
} from '#lib/shared/data.js';
import { wideSetup } from '#lib/components/bikes/lazy.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [builds, types, templates, bikes, catalog] = await Promise.all([
		loadGenericBuilds(fetch),
		// Which kinds a part's subtype takes, for the suggested rules.
		loadComponentTypes(fetch),
		loadRuleTemplates(fetch),
		loadBikes(fetch).then(active),
		loadCatalog(fetch),
		wideSetup.ready()
	]);
	return {
		builds,
		types,
		catalog,
		templates,
		firstBike: bikes.length === 0
	};
};
