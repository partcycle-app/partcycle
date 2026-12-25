import { api, problemOf } from './api/client.js';
import { allPages } from './api/pages.js';
import type { UnitSystem } from './format.js';
import { buildGarage, type BikeSummary } from './garage.js';

const storageKey = 'menu';

/** The menu is open until the user closes it; each browser remembers its own. */
export function readMenuOpen(storage: Pick<Storage, 'getItem'>): boolean {
	return storage.getItem(storageKey) !== 'closed';
}

export function storeMenuOpen(storage: Pick<Storage, 'setItem'>, open: boolean): void {
	storage.setItem(storageKey, open ? 'open' : 'closed');
}

const graphemes = new Intl.Segmenter();

/** The first `count` characters as people see them; an emoji counts as one. */
function start(text: string, count: number): string {
	return Array.from(graphemes.segment(text), ({ segment }) => segment)
		.slice(0, count)
		.join('');
}

/** Two letters for a bike in the closed menu: "Canyon Grizl" is CG, "Gravel" is Gr. */
export function initials(name: string): string {
	const [first = '', second] = name.trim().split(/\s+/);
	return second === undefined ? start(first, 2) : start(first, 1) + start(second, 1);
}

/** What needs attention on a bike, e.g. "1 due, 2 soon"; empty when all is OK. */
export function attention(bike: Pick<BikeSummary, 'due' | 'soon'>): string {
	return [bike.due > 0 && `${String(bike.due)} due`, bike.soon > 0 && `${String(bike.soon)} soon`]
		.filter(Boolean)
		.join(', ');
}

export interface MenuData {
	bikes: BikeSummary[];
	/** Rides to resolve. */
	toResolve: number;
}

/** How many rides to resolve there are. Phones show it on Rides. */
export async function loadToResolve(): Promise<number> {
	const result = await api.GET('/v1/activity-conflicts/count');
	if (result.data === undefined) {
		const problem = problemOf(result);
		throw new Error(problem.detail ?? problem.title);
	}
	return result.data.count;
}

export async function loadMenu(units: UnitSystem): Promise<MenuData> {
	const [bikes, parts, rules, toResolve] = await Promise.all([
		allPages((cursor) => api.GET('/v1/bikes', { params: { query: { limit: 200, cursor } } })),
		allPages((cursor) => api.GET('/v1/components', { params: { query: { limit: 200, cursor } } })),
		allPages(() => api.GET('/v1/service-rules')),
		loadToResolve()
	]);
	return { bikes: buildGarage(bikes, parts, rules, units, new Date()).bikes, toResolve };
}
