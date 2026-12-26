import { api, problemOf } from './api/client.js';
import { allPages } from './api/pages.js';
import type { components } from './api/schema';
import { slotSuffix, typeLabel } from './bike.js';
import type { UnitSystem } from './format.js';
import { ruleAction } from './garage.js';
import { fieldTexts, kindUnits, ownIntervals, readOwn, type OwnTexts } from './rule-card.js';
import { fits, templateInterval } from './setup.js';

type Bike = components['schemas']['Bike'];
type CatalogItem = components['schemas']['CatalogItem'];
type CreateRule = components['schemas']['CreateRule'];
type ServiceKind = components['schemas']['ServiceKind'];
type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type RuleTemplate = components['schemas']['RuleTemplate'];

/** What to add: a type, with the subtype where it changes the maintenance. */
export interface PartKind {
	type: ComponentType;
	subtype: string | null;
	/** "Chain", "Rigid fork" */
	label: string;
}

const kindOf = (type: ComponentType): PartKind => ({
	type,
	subtype: null,
	label: typeLabel(type)
});

/** Everything that can be added, as the first step lists it. */
export const kindGroups: { label: string; kinds: PartKind[] }[] = [
	{
		label: 'Drivetrain',
		kinds: [kindOf('chain'), kindOf('cassette'), kindOf('freehub'), kindOf('bottom_bracket')]
	},
	{
		label: 'Wheels and brakes',
		kinds: [
			kindOf('tire'),
			kindOf('front_wheel'),
			kindOf('rear_wheel'),
			{ ...kindOf('bearing'), label: 'Wheel bearing' },
			kindOf('brake'),
			kindOf('pads'),
			kindOf('rotor')
		]
	},
	{
		label: 'Frame and suspension',
		kinds: [
			{ ...kindOf('fork'), label: 'Suspension fork' },
			{ type: 'fork', subtype: 'rigid', label: 'Rigid fork' },
			kindOf('rear_shock'),
			kindOf('headset')
		]
	}
];

export function findKind(type: string | null, subtype: string | null): PartKind | null {
	const kinds = kindGroups.flatMap((group) => group.kinds).filter((kind) => kind.type === type);
	return kinds.find((kind) => kind.subtype === subtype) ?? kinds[0] ?? null;
}

/** One spot on a bike that takes a type of part. */
export interface MountPlace {
	/** Unique among all bikes, see `placeKey`. */
	key: string;
	bike: { id: string; name: string };
	/** The bike, or the wheel the slot belongs to. */
	parent: string;
	slot: string;
	/** "Grinder", "Grinder, rear wheel", "Grinder, front" */
	label: string;
	/** What is mounted there now and would come off. */
	current: { id: string; name: string; distance: number } | null;
}

export function placeKey(parent: string, slot: string): string {
	return `${parent}:${slot}`;
}

/** Every spot on the bikes that takes a part of `type`, free or taken. */
export function mountPlaces(
	type: ComponentType,
	bikes: Bike[],
	parts: Component[],
	types: ComponentTypeEntry[]
): MountPlace[] {
	const slotsOf = new Map(types.map((entry) => [entry.key, entry.slots]));
	const mounted = new Map(
		parts.flatMap((part) =>
			part.mount === null || part.mount === undefined
				? []
				: [[placeKey(part.mount.parent_id, part.mount.slot), part] as const]
		)
	);
	const places: MountPlace[] = [];
	// These only go on the rear wheel, so naming the wheel says nothing.
	const oneWheel = type === 'cassette' || type === 'freehub';
	for (const bike of bikes) {
		const walk = (
			parent: string,
			parentType: ComponentType,
			on: string | null,
			depth: number
		): void => {
			for (const slot of slotsOf.get(parentType) ?? []) {
				const fitsBike =
					slot.bike_types === null ||
					slot.bike_types === undefined ||
					slot.bike_types.some((bikeType) => bikeType === bike.bike_type);
				if (!fitsBike) {
					continue;
				}
				const key = placeKey(parent, slot.key);
				const part = mounted.get(key);
				if (slot.component_type === type) {
					places.push({
						key,
						bike: { id: bike.id, name: bike.name },
						parent,
						slot: slot.key,
						label: [bike.name, oneWheel ? null : on, slotSuffix(slot.key)]
							.filter(Boolean)
							.join(', '),
						current:
							part === undefined
								? null
								: { id: part.id, name: part.name, distance: part.usage.distance }
					});
				}
				// The bound only guards against bad data (a mount cycle).
				if (part !== undefined && depth < 8) {
					const wheel = part.type === 'front_wheel' || part.type === 'rear_wheel';
					walk(part.id, part.type, wheel ? typeLabel(part.type).toLowerCase() : on, depth + 1);
				}
			}
		};
		walk(bike.id, 'bike', null, 0);
	}
	return places;
}

/** A service the new part can have a reminder for. */
export interface Reminder {
	kind: ServiceKind;
	/** "Wax" */
	action: string;
	/** "Suggested every 400 km" */
	note: string;
	/** Where the suggested interval comes from; `null` without one. */
	template: string | null;
	/** What the interval's fields start with: the suggestion, else empty. */
	texts: OwnTexts;
}

/** The reminders a part of this kind can have, those with a suggested interval first. */
export function remindersFor(
	{ type, subtype }: Pick<PartKind, 'type' | 'subtype'>,
	templates: RuleTemplate[],
	types: ComponentTypeEntry[],
	units: UnitSystem
): Reminder[] {
	const entry = types.find((candidate) => candidate.key === type);
	const suggested = templates
		.filter((template) => template.component_type === type && fits(entry, subtype, template.kind))
		.map((template) => ({
			kind: template.kind,
			action: ruleAction(template.kind),
			note: `Suggested ${templateInterval(template, units)}`,
			template: template.key,
			texts: fieldTexts(template.kind, template, units)
		}));
	const others = (entry?.service_kinds ?? [])
		.filter((kind) => fits(entry, subtype, kind) && !suggested.some((r) => r.kind === kind))
		.map((kind) => ({
			kind,
			action: ruleAction(kind),
			note: 'Set your own interval',
			template: null,
			texts: {}
		}));
	return [...suggested, ...others];
}

/**
 * The rule to create for a reminder whose fields say `texts`: a suggestion left
 * as it is keeps its source. `null` when they are no interval.
 */
export function reminderRule(
	{ kind, template, texts: start }: Reminder,
	texts: OwnTexts,
	units: UnitSystem
): Omit<CreateRule, 'component_id'> | null {
	if (template !== null && kindUnits(kind).every((unit) => texts[unit] === start[unit])) {
		return { template };
	}
	const amounts = readOwn(kind, texts, units);
	return amounts === null ? null : { kind, ...ownIntervals(amounts) };
}

/** "KMC X12", as it is typed and suggested. */
export function itemName(item: Pick<CatalogItem, 'brand' | 'model' | 'generic'>): string {
	return item.generic ? item.model : `${item.brand} ${item.model}`;
}

/** The catalog entry that was typed or picked, whatever its case. */
export function findItem(
	items: CatalogItem[],
	type: ComponentType,
	typed: string
): CatalogItem | null {
	const wanted = typed.trim().toLowerCase();
	return (
		items.find((item) => item.type === type && itemName(item).toLowerCase() === wanted) ?? null
	);
}

/** Entries of `type` whose name has every word of `query`, generic ones first. */
export function suggestItems(
	items: CatalogItem[],
	type: ComponentType,
	query: string
): CatalogItem[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);
	return items
		.filter((item) => {
			const name = itemName(item).toLowerCase();
			return item.type === type && words.every((word) => name.includes(word));
		})
		.sort(
			(a, b) =>
				Number(b.generic) - Number(a.generic) ||
				// "9-speed" before "10-speed".
				itemName(a).localeCompare(itemName(b), 'en', { numeric: true })
		);
}

/** Entries that contain every word of `query`, only of types that can be added. */
export function searchItems(items: CatalogItem[], query: string): CatalogItem[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);
	return items.filter((item) => {
		const name = `${item.brand} ${item.model}`.toLowerCase();
		return findKind(item.type, null) !== null && words.every((word) => name.includes(word));
	});
}

export type AddPartData = Awaited<ReturnType<typeof loadAddPart>>;

/** What the form for a new part needs, whatever its kind. */
export async function loadAddPart(fetch: typeof globalThis.fetch) {
	const [bikes, parts, types, templates, catalog] = await Promise.all([
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages(() => api.GET('/v1/component-types', { fetch })),
		allPages(() => api.GET('/v1/service-rule-templates', { fetch })),
		allPages((cursor) =>
			api.GET('/v1/catalog/items', { fetch, params: { query: { limit: 200, cursor } } })
		)
	]);
	return { bikes, parts, types, templates, catalog };
}

/**
 * Hangs a part from stock on `place`; what is there now comes off and goes to
 * stock, or is retired. The reason when the server refuses, else `null`.
 */
export async function mountAt(
	id: string,
	place: MountPlace,
	at: string,
	retire: boolean
): Promise<string | null> {
	const result =
		place.current === null
			? await api.POST('/v1/components/{id}/mount', {
					params: { path: { id } },
					body: { parent_id: place.parent, slot: place.slot, at }
				})
			: await api.POST('/v1/components/{id}/replace', {
					params: { path: { id: place.current.id } },
					body: { replacement_id: id, at, retire }
				});
	if (result.data !== undefined) {
		return null;
	}
	const problem = problemOf(result);
	return problem.detail ?? problem.title;
}
