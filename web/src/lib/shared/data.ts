import { dataOrError } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { components } from '#lib/api/schema.js';
import { hiddenRules } from './hidden.svelte.js';

/**
 * Lists that many screens need, loaded in one place. A page, the menu and the
 * pane beside it ask at about the same time and get the same answer.
 *
 * An answer is good until something is saved (see `forgetLists`), and at most
 * for `userAge`: rides also arrive without the app. Nobody may change the
 * lists; `toSorted` and `filter` make a new one.
 */

type Fetch = typeof globalThis.fetch;
type Schemas = components['schemas'];

/** The user's own things: about as long as it takes to look around. */
const userAge = 30_000;
/** The catalog and the like only change with a new version of the server. */
const catalogAge = 3_600_000;

const ofUser: (() => void)[] = [];

function shared<T>(age: number, load: (fetch: Fetch) => Promise<T>): (fetch: Fetch) => Promise<T> {
	let kept: { until: number; answer: Promise<T> } | null = null;
	if (age === userAge) {
		ofUser.push(() => {
			kept = null;
		});
	}
	return (fetch) => {
		const now = Date.now();
		if (kept !== null && now < kept.until) {
			return kept.answer;
		}
		const asked = { until: now + age, answer: load(fetch) };
		kept = asked;
		// A failure is not kept: the next one asks again.
		asked.answer.catch(() => {
			if (kept === asked) {
				kept = null;
			}
		});
		return asked.answer;
	};
}

/**
 * The next one who asks gets the user's lists anew. Every request that changes
 * something calls it (see `forgetOnWrite`); call it for changes from elsewhere.
 */
export function forgetLists(): void {
	for (const forget of ofUser) {
		forget();
	}
}

/**
 * Forgets the lists with every request that is not a GET: when it leaves, and
 * once it is answered, as a list asked for in between may not know of it.
 */
export function forgetOnWrite(): void {
	const forget = ({ request }: { request: Request }): void => {
		if (request.method !== 'GET') {
			forgetLists();
		}
	};
	api.use({ onRequest: forget, onResponse: forget, onError: forget });
}

/** All bikes, the retired ones too. */
export const loadBikes = shared<Schemas['Bike'][]>(userAge, (fetch) =>
	allPages((cursor) =>
		api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
	)
);

/** All parts, the retired ones too. */
export const loadParts = shared<Schemas['Component'][]>(userAge, (fetch) =>
	allPages((cursor) =>
		api.GET('/v1/components', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
	)
);

/** The bikes or parts that are not retired. */
export function active<T extends { retired_at: string | null }>(items: T[]): T[] {
	return items.filter((item) => item.retired_at === null);
}

const loadAllRules = shared<Schemas['ServiceRule'][]>(userAge, (fetch) =>
	allPages(() => api.GET('/v1/service-rules', { fetch }))
);

/** The user's rules, a handful per part, without those being removed. */
export async function loadRules(fetch: Fetch): Promise<Schemas['ServiceRule'][]> {
	const rules = await loadAllRules(fetch);
	return rules.filter((rule) => !hiddenRules.ids.includes(rule.id));
}

/** How many rides were recorded twice and wait for a decision. */
export const countConflicts = shared<number>(userAge, async (fetch) => {
	const result = await api.GET('/v1/activity-conflicts/count', { fetch });
	return dataOrError(result).count;
});

/** Which slots, subtypes and services there are. */
export const loadComponentTypes = shared<Schemas['ComponentTypeEntry'][]>(catalogAge, (fetch) =>
	allPages(() => api.GET('/v1/component-types', { fetch }))
);

/** The rules to suggest, for any part; the intervals of a certain part's maker are not in it. */
export const loadRuleTemplates = shared<Schemas['RuleTemplate'][]>(catalogAge, (fetch) =>
	allPages(() => api.GET('/v1/service-rule-templates', { fetch }))
);

/** Generic builds stand for a kind of bike: one per type. */
export const loadGenericBuilds = shared(catalogAge, async (fetch) => {
	const builds = await allPages(() => api.GET('/v1/catalog/builds', { fetch }));
	return builds.filter((build) => build.generic);
});

/** Every product of the catalog. */
export const loadCatalog = shared<Schemas['CatalogItem'][]>(catalogAge, (fetch) =>
	allPages((cursor) =>
		api.GET('/v1/catalog/items', { fetch, params: { query: { limit: 200, cursor } } })
	)
);

/** What is used up in a service: the products of one type of the catalog. */
const loadConsumables = (type: 'lubricant' | 'sealant') =>
	shared<Schemas['CatalogItem'][]>(catalogAge, (fetch) =>
		allPages((cursor) =>
			api.GET('/v1/catalog/items', { fetch, params: { query: { type, limit: 200, cursor } } })
		)
	);

/** The lubricants of the catalog, waxes included. */
export const loadLubricants = loadConsumables('lubricant');

/** The tubeless sealants of the catalog. */
export const loadSealants = loadConsumables('sealant');
