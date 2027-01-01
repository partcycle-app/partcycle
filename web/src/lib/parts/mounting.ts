import { ask } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import {
	active,
	loadBikes,
	loadCatalog,
	loadComponentTypes,
	loadParts,
	loadRuleTemplates
} from '#lib/shared/data.js';
import type { components } from '#lib/api/schema.js';
import { slotSuffix, typeLabel } from './labels.js';

type Bike = components['schemas']['Bike'];
type CatalogItem = components['schemas']['CatalogItem'];
type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type Subtype = components['schemas']['Subtype'];

/** What to add: a type, with the subtype where it changes the maintenance. */
export interface PartKind {
	type: ComponentType;
	subtype: Subtype | null;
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
	bike: { id: string; name: string; type: Bike['bike_type'] };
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
			part.mount === null ? [] : [[placeKey(part.mount.parent_id, part.mount.slot), part] as const]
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
					slot.bike_types.some((bikeType) => bikeType === bike.bike_type);
				if (!fitsBike) {
					continue;
				}
				const key = placeKey(parent, slot.key);
				const part = mounted.get(key);
				if (slot.component_type === type) {
					places.push({
						key,
						bike: { id: bike.id, name: bike.name, type: bike.bike_type },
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

/** Entries that contain every word of `query`, only of types that can be added. */
export function searchItems(items: CatalogItem[], query: string): CatalogItem[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);
	return items.filter((item) => {
		const name = `${item.brand} ${item.model}`.toLowerCase();
		return findKind(item.type, null) !== null && words.every((word) => name.includes(word));
	});
}

/** The spot to suggest: a free one before one where a part would come off. */
export function firstPlace(places: MountPlace[]): MountPlace | null {
	return places.find((place) => place.current === null) ?? places[0] ?? null;
}

/**
 * The kinds that bike `id` has a spot for, grouped as in `kindGroups`: no
 * freehub without a rear wheel. Empty when the bike is not among the active ones.
 */
export function kindGroupsFor(
	id: string,
	{ bikes, parts, types }: Pick<AddPartData, 'bikes' | 'parts' | 'types'>
): typeof kindGroups {
	const bike = bikes.filter((candidate) => candidate.id === id);
	return kindGroups
		.map(({ label, kinds }) => ({
			label,
			kinds: kinds.filter((kind) => mountPlaces(kind.type, bike, parts, types).length > 0)
		}))
		.filter((group) => group.kinds.length > 0);
}

export type AddPartData = Awaited<ReturnType<typeof loadAddPart>>;

/** What the form for a new part needs, whatever its kind. */
export async function loadAddPart(fetch: typeof globalThis.fetch) {
	const [bikes, parts, types, templates, catalog] = await Promise.all([
		loadBikes(fetch).then(active),
		loadParts(fetch).then(active),
		loadComponentTypes(fetch),
		loadRuleTemplates(fetch),
		loadCatalog(fetch)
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
	const answer = await (place.current === null
		? ask(
				api.POST('/v1/components/{id}/mount', {
					params: { path: { id } },
					body: { parent_id: place.parent, slot: place.slot, at }
				})
			)
		: ask(
				api.POST('/v1/components/{id}/replace', {
					params: { path: { id: place.current.id } },
					body: { replacement_id: id, at, retire }
				})
			));
	return answer.ok ? null : answer.message;
}
