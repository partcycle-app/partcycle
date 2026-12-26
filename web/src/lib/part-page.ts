import { api, problemOf } from './api/client.js';
import { allPages } from './api/pages.js';
import type { components } from './api/schema';
import { buildSubtree, type SubtreeRow } from './bike.js';
import type { UnitSystem } from './format.js';
import { buildHistory, type HistoryEntry } from './part.js';
import { ownKinds, suggestedRules, type SuggestedRule } from './suggested-rules.js';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];
type ComponentDetail = components['schemas']['ComponentDetail'];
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
}

/** Everything a part view shows: the part page, or the detail panel on a wide bike page. */
export interface PartView {
	part: ComponentDetail;
	children: SubtreeRow[];
	/** The bike the part sits on, through wheels and the like. */
	bike: { id: string; name: string } | null;
	rules: ServiceRule[];
	/** Reminders it could have, but has not. */
	suggested: SuggestedRule[];
	/** Services without a reminder, for one with an interval of the user's own. */
	ownKinds: ServiceKind[];
	history: HistoryEntry[];
}

/** The user's rules, bikes and parts, all pages. */
export async function loadPartLists(fetch: Fetch): Promise<PartLists> {
	const [rules, bikes, parts, templates, types] = await Promise.all([
		// All rules: the part's own and those of the parts mounted on it.
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		// Names for the mount history, which also has retired ones, and the bike the part sits on.
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { status: 'all', limit: 200, cursor } } })
		),
		// To say which of the parts mounted on it could have a rule.
		allPages(() => api.GET('/v1/service-rule-templates', { fetch })),
		// Which services fit which part.
		allPages(() => api.GET('/v1/component-types', { fetch }))
	]);
	return { rules, bikes, parts, templates, types };
}

/** The lists of a page: loaded once for all its parts, and again with new page data. */
export function sharedPartLists(): (source: object) => Promise<PartLists> {
	let loaded: { source: object; lists: Promise<PartLists> } | null = null;
	return (source) => {
		if (loaded?.source !== source) {
			loaded = { source, lists: loadPartLists(fetch) };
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

/**
 * Loads part `id` with its history. `lists` may be shared between several
 * calls (the bike page loads them once for every part the user selects).
 */
export async function loadPartView(
	fetch: Fetch,
	id: string,
	units: UnitSystem,
	lists: Promise<PartLists>,
	now: Date
): Promise<PartView> {
	const path = { id };
	const [part, services, measurements, mounts, own, { rules, bikes, parts, templates, types }] =
		await Promise.all([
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
			// With the intervals for this very part, e.g. its maker's.
			allPages(() =>
				api.GET('/v1/service-rule-templates', { fetch, params: { query: { component_id: id } } })
			),
			lists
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
	let current = part.data.mount?.parent_id;
	for (let depth = 0; depth < 16 && current !== undefined; depth += 1) {
		bike = bikeById.get(current) ?? null;
		if (bike !== null) {
			break;
		}
		current = partById.get(current)?.mount?.parent_id;
	}

	const ownRules = rules.filter((rule) => rule.component_id === id);
	return {
		part: part.data,
		children: buildSubtree(part.data.id, parts, rules, units, now, templates),
		bike: bike === null ? null : { id: bike.id, name: bike.name },
		// Nothing comes up on a retired part any more.
		rules: (part.data.retired_at ?? null) === null ? ownRules : [],
		suggested: suggestedRules(part.data, own, ownRules, units),
		ownKinds: ownKinds(part.data, types, ownRules),
		history: buildHistory(services, measurements, mounts, nameOf, now)
	};
}
