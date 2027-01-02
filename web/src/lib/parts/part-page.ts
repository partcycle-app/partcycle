import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import {
	loadBikes,
	loadComponentTypes,
	loadParts,
	loadRuleTemplates,
	loadRules
} from '#lib/shared/data.js';
import type { components } from '#lib/api/schema.js';
import { buildSubtree, type SubtreeRow } from './rows.js';
import { drawnAs, type PartOnBike, type WheelSide } from './drawn.js';
import type { UnitSystem } from '#lib/shared/format.js';
import { statusOf, worst, type Status } from '#lib/service/status.js';
import { partLife, type PartLife } from './part-life.js';
import { buildHistory, type HistoryEntry } from './history.js';
import {
	loadProductNames,
	productsInUse,
	type ProductNames,
	type ProductsInUse
} from '#lib/service/products.js';
import { reminderKinds } from '#lib/service/reminder.js';
import { suggestedRules, type SuggestedRule } from '#lib/service/suggested-rules.js';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];
type ComponentDetail = components['schemas']['ComponentDetail'];
type Measurement = components['schemas']['Measurement'];
type Service = components['schemas']['Service'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

type Fetch = typeof fetch;

/** Lists every part view needs, whichever part it shows. */
export interface PartLists {
	rules: ServiceRule[];
	bikes: Bike[];
	parts: Component[];
	templates: RuleTemplate[];
	types: ComponentTypeEntry[];
	products: ProductNames;
}

/** Everything a part view shows: the part page, or the detail panel on a wide bike page. */
export interface PartView {
	part: ComponentDetail;
	children: SubtreeRow[];
	/** The bike the part sits on, through wheels and the like. */
	bike: { id: string; name: string; type: Bike['bike_type'] } | null;
	/** Where the drawing shows it, if it does. */
	drawn: PartOnBike[];
	rules: ServiceRule[];
	/** Newest first. */
	services: Service[];
	measurements: Measurement[];
	/** Reminders it could have, but has not. */
	suggested: SuggestedRule[];
	/** Services it can get a reminder for. */
	reminderKinds: ServiceKind[];
	/** Every component type, for the units of its service kinds. */
	types: ComponentTypeEntry[];
	history: HistoryEntry[];
	/** The wax a chain runs on, the sealant in a tire, if known. */
	inUse: ProductsInUse;
}

/** The user's rules, bikes and parts, all pages. */
export async function loadPartLists(fetch: Fetch): Promise<PartLists> {
	const [rules, bikes, parts, templates, types, products] = await Promise.all([
		// All rules: the part's own and those of the parts mounted on it.
		loadRules(fetch),
		// Names for the mount history, which also has retired ones, and the bike the part sits on.
		loadBikes(fetch),
		loadParts(fetch),
		// To say which of the parts mounted on it could have a rule.
		loadRuleTemplates(fetch),
		// Which services fit which part.
		loadComponentTypes(fetch),
		// To name the wax or sealant of a service.
		loadProductNames(fetch)
	]);
	return { rules, bikes, parts, templates, types, products };
}

/** The lists of a page: loaded once for all its parts, and again with new page data. */
export function sharedPartLists(): (source: object) => Promise<PartLists> {
	let loaded: { source: object; lists: Promise<PartLists> } | null = null;
	return (source) => {
		if (loaded?.source !== source) {
			const next = { source, lists: loadPartLists(fetch) };
			loaded = next;
			// Not kept if it failed: the next part asks again.
			next.lists.catch(() => {
				if (loaded === next) {
					loaded = null;
				}
			});
		}
		return loaded.lists;
	};
}

/** Failed to load a part: `status` is 404 for a part that isn't there (or not the user's). */
export class PartLoadError extends Error {
	readonly status: number;

	constructor(status: number, message: string) {
		super(message);
		this.status = status;
	}
}

/** The suggested rules for this very part, e.g. with its maker's intervals. */
export function loadOwnTemplates(fetch: Fetch, id: string): Promise<RuleTemplate[]> {
	return allPages(() =>
		api.GET('/v1/service-rule-templates', { fetch, params: { query: { component_id: id } } })
	);
}

/** The services that a part can still get a reminder for: none once it is retired. */
export function openKinds(
	part: ComponentDetail,
	types: ComponentTypeEntry[],
	rules: ServiceRule[]
): ServiceKind[] {
	return part.retired_at === null
		? reminderKinds(
				part,
				types,
				rules.map((rule) => rule.kind)
			)
		: [];
}

/**
 * Loads part `id` with its history. `lists` may be shared between several
 * calls (the bike page loads them once for every part the user selects).
 */
export async function loadPartView(
	fetch: Fetch,
	id: string,
	/** May still be loading: nothing waits for it. */
	unitSystem: UnitSystem | Promise<UnitSystem>,
	lists: Promise<PartLists>,
	now: Date
): Promise<PartView> {
	const path = { id };
	const [
		part,
		services,
		measurements,
		mounts,
		own,
		{ rules, bikes, parts, templates, types, products },
		units
	] = await Promise.all([
		api.GET('/v1/components/{id}', { fetch, params: { path } }),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/services', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/measurements', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/mounts', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		loadOwnTemplates(fetch, id),
		lists,
		unitSystem
	]);
	if (part.data === undefined) {
		const problem = problemOf(part);
		throw new PartLoadError(problem.status, problem.detail ?? problem.title);
	}

	const bikeById = new Map(bikes.map((b) => [b.id, b]));
	const partById = new Map(parts.map((p) => [p.id, p]));
	const nameOf = (other: string): string =>
		bikeById.get(other)?.name ?? partById.get(other)?.name ?? 'a removed part';

	// Walk up the mount tree to the bike (a tire hangs on a wheel on a bike).
	let bike = null;
	let side: WheelSide | null = null;
	let current = part.data.mount?.parent_id;
	for (let depth = 0; depth < 16 && current !== undefined; depth += 1) {
		bike = bikeById.get(current) ?? null;
		if (bike !== null) {
			break;
		}
		const parent = partById.get(current);
		if (parent?.type === 'front_wheel' || parent?.type === 'rear_wheel') {
			side = parent.type === 'front_wheel' ? 'front' : 'rear';
		}
		current = parent?.mount?.parent_id;
	}
	const place = drawnAs(part.data.type, part.data.mount?.slot ?? null, side);
	const ownRules = rules.filter((rule) => rule.component_id === id);
	const kinds = openKinds(part.data, types, ownRules);
	return {
		part: part.data,
		children: buildSubtree(part.data.id, parts, rules, units, now, templates),
		bike: bike === null ? null : { id: bike.id, name: bike.name, type: bike.bike_type },
		drawn:
			place === null
				? []
				: [{ id, drawn: place, status: ownRules.map(statusOf).reduce<Status>(worst, 'ok') }],
		// Nothing comes up on a retired part any more.
		rules: part.data.retired_at === null ? ownRules : [],
		suggested: suggestedRules(own, kinds, units),
		reminderKinds: kinds,
		types,
		services,
		measurements,
		history: buildHistory(services, measurements, mounts, nameOf, products, now),
		inUse: productsInUse(services, products)
	};
}

/** The part page: the part, and what it went through over the distance ridden. */
export interface PartPage extends PartView {
	life: PartLife;
}

export async function loadPartPage(
	fetch: Fetch,
	id: string,
	/** May still be loading: nothing waits for it. */
	units: Promise<UnitSystem>,
	now: Date
): Promise<PartPage> {
	const lists = loadPartLists(fetch);
	const [view, usage, { bikes }] = await Promise.all([
		loadPartView(fetch, id, units, lists, now),
		api.GET('/v1/components/{id}/usage-history', { fetch, params: { path: { id } } }),
		lists
	]);
	if (usage.data === undefined) {
		const problem = problemOf(usage);
		throw new PartLoadError(problem.status, problem.detail ?? problem.title);
	}
	const names = new Map(bikes.map((bike) => [bike.id, bike.name]));
	return { ...view, life: partLife(usage.data, (bike) => names.get(bike) ?? 'a removed bike') };
}
