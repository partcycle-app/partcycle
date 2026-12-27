import { api, problemOf } from './api/client.js';
import { allPages } from './api/pages.js';
import {
	active,
	loadBikes,
	loadCatalog,
	loadComponentTypes,
	loadLubricants,
	loadParts,
	loadRules
} from './data.js';
import type { components } from './api/schema';
import { buildSubtree, partLabel, typeLabel } from './bike.js';
import { findKind, mountPlaces, placeKey } from './mounting.js';
import { drawnAs, type WheelSide } from './drawn.js';
import { formatDistance, type UnitSystem } from './format.js';
import { ruleAction, ruleDetail, statusOf } from './garage.js';
import { PartLoadError } from './part-page.js';
import { stockFor } from './service.js';

type ComponentType = components['schemas']['ComponentType'];

/** What can be done to a part, in a sheet or in the pane of the wide bike page. */
export type PartAction = 'service' | 'swap' | 'unmount' | 'mount' | 'retire' | 'delete' | 'edit';

/** A form that is open in the pane. */
export interface PaneForm {
	id: string;
	action: PartAction;
	/** The service to preselect. */
	kind: string | null;
	/** Opens the service form on its "Push back" tab. */
	pushBack?: boolean;
	/** The bike itself, for its own rules. */
	isBike?: boolean;
}

/** The form for a new part, open in the pane. */
export interface AddForm {
	action: 'add';
	type: ComponentType | null;
	subtype?: string | null;
	/** Brand and model picked before. */
	model?: string;
	/** Key of the spot it goes to when that is settled (see `placeKey`). */
	place: string | null;
	/** Puts in a new part even if a spare is in stock. */
	fresh?: boolean;
}

/** The form that an address of "Add part" asks for, `null` if it is about something else. */
export function addFormOf(search: URLSearchParams): AddForm | null {
	if (!search.has('add')) {
		return null;
	}
	const kind = findKind(search.get('type'), search.get('subtype'));
	const parent = search.get('parent');
	const slot = search.get('slot');
	return {
		action: 'add',
		type: kind?.type ?? null,
		subtype: kind?.subtype ?? null,
		model: search.get('model') ?? '',
		// A spot is only settled for a known kind.
		place: kind === null || parent === null || slot === null ? null : placeKey(parent, slot),
		fresh: search.has('fresh')
	};
}

type CatalogItem = components['schemas']['CatalogItem'];

/** The waxes to choose from, and the one the chain was waxed with last. */
export interface Waxes {
	catalog: CatalogItem[];
	last: string | null;
}

async function loadWaxes(fetch: typeof globalThis.fetch, id: string): Promise<Waxes> {
	const [catalog, services] = await Promise.all([
		loadLubricants(fetch),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/services', {
				fetch,
				params: { path: { id }, query: { kind: 'wax', limit: 200, cursor } }
			})
		)
	]);
	// Newest first; a waxing without a product says nothing about the wax.
	const last = services.find((s) => typeof s.product_id === 'string');
	return { catalog, last: last?.product_id ?? null };
}

/** What the form for editing a part starts from. */
export interface PartEdit {
	brand: string | null;
	model: string | null;
	/** Metres and seconds ridden before the first ride here. */
	initial: { distance: number; movingTime: number };
	/** Models to suggest. */
	catalog: CatalogItem[];
	/** Of the parts it hangs on, the one mounted last: an older part was on the bike before it. */
	parent: { name: string; at: string } | null;
	/** Parts on it went on together with it: a new day counts for them too. */
	carries: boolean;
}

/** Which services fit a part, and what is measured on it. */
function servicesOf(
	types: components['schemas']['ComponentTypeEntry'][],
	part: { type: ComponentType; subtype?: string | null }
) {
	const type = types.find((t) => t.key === part.type);
	// A subtype may differ from its type (a rigid fork: replace only).
	const override = type?.subtype_overrides.find((o) => o.subtype === part.subtype);
	return {
		service_kinds: override?.service_kinds ?? type?.service_kinds ?? [],
		measurement: type?.measurement ?? null,
		measure_alone: type?.measure_alone ?? false
	};
}

/** What a form for `action` needs to know. Throws `PartLoadError`. */
export async function loadPartAction(
	fetch: typeof globalThis.fetch,
	id: string,
	action: PartAction,
	/** The service to preselect. */
	kind: string | null,
	/** May still be loading: nothing waits for it. */
	units: UnitSystem | Promise<UnitSystem>,
	/** Opens the service form on its "Push back" tab. */
	pushBack = false,
	/** `id` is a bike, which the API does not serve as a component. */
	isBike = false
) {
	const path = { id };
	// The lists say what kind of part it is, mostly before the part itself is here.
	const waxesOf = async (): Promise<Waxes | null> => {
		const [listed, known] = await Promise.all([loadParts(fetch), loadComponentTypes(fetch)]);
		const part = listed.find((p) => p.id === id);
		return part !== undefined && servicesOf(known, part).service_kinds.includes('wax')
			? loadWaxes(fetch, id)
			: null;
	};
	const [component, rules, bikes, parts, types, waxes, catalog, system] = await Promise.all([
		isBike ? null : api.GET('/v1/components/{id}', { fetch, params: { path } }),
		loadRules(fetch),
		loadBikes(fetch).then(active),
		loadParts(fetch).then(active),
		// Which service kinds fit which part, and what is measured on it.
		loadComponentTypes(fetch),
		action === 'service' && !isBike ? waxesOf() : null,
		action === 'edit' ? loadCatalog(fetch) : [],
		units
	]);
	const own = rules.filter((r) => r.component_id === id);

	if (component?.data === undefined) {
		// Rules on the bike itself (cleaning it) log their service here too,
		// also from a link that does not say that it is a bike.
		const bike = bikes.find((b) => b.id === id);
		if (bike !== undefined && action === 'service') {
			return {
				action,
				subject: {
					id: bike.id,
					name: bike.name,
					type: 'bike' as const,
					isBike: true,
					usage: bike.usage,
					wear: [],
					mount: null
				},
				bike: { id: bike.id, name: bike.name, type: bike.bike_type ?? 'gravel' },
				drawn: [],
				componentType: servicesOf(types, { type: 'bike' }),
				rules: own,
				stock: [],
				children: [],
				used: true,
				retired: false,
				edit: null,
				places: [],
				waxes: null,
				kind,
				pushBack
			};
		}
		if (component === null) {
			throw new PartLoadError(404, 'Bike not found');
		}
		const problem = problemOf(component);
		throw new PartLoadError(problem.status, problem.detail ?? problem.title);
	}

	const part = component.data;
	if (action === 'service' && !part.serviceable) {
		// Nothing to service (a rigid fork); swapping and unmounting still work.
		throw new PartLoadError(404, 'This part has nothing to service');
	}
	const bikeById = new Map(bikes.map((b) => [b.id, b]));
	const partById = new Map(parts.map((p) => [p.id, p]));

	// Walk up the mount tree to the bike (a tire hangs on a wheel on a bike).
	let bike = null;
	let side: WheelSide | null = null;
	let current = part.mount?.parent_id;
	let latest: PartEdit['parent'] = null;
	for (let depth = 0; depth < 16 && current !== undefined; depth += 1) {
		bike = bikeById.get(current) ?? null;
		if (bike !== null) {
			break;
		}
		const parent = partById.get(current);
		const mount = parent?.mount;
		if (
			parent !== undefined &&
			mount !== null &&
			mount !== undefined &&
			(latest === null || Date.parse(mount.mounted_at) > Date.parse(latest.at))
		) {
			latest = { name: typeLabel(parent.type).toLowerCase(), at: mount.mounted_at };
		}
		if (mount?.slot === 'front_wheel' || mount?.slot === 'rear_wheel') {
			side = mount.slot === 'front_wheel' ? 'front' : 'rear';
		}
		current = mount?.parent_id;
	}
	const componentType = servicesOf(types, part);
	const place = drawnAs(part.type, part.mount?.slot ?? null, side);

	return {
		action,
		subject: {
			id: part.id,
			name: part.name,
			type: part.type,
			isBike: false,
			usage: part.usage,
			wear: part.wear,
			mount: part.mount ?? null
		},
		bike: bike === null ? null : { id: bike.id, name: bike.name, type: bike.bike_type ?? 'gravel' },
		// Lit in the drawing behind the sheet while it is due.
		drawn:
			place !== null && own.some((r) => r.status.due)
				? [{ id: part.id, drawn: place, status: 'due' as const }]
				: [],
		componentType,
		waxes,
		rules: own,
		stock: stockFor(part, parts),
		children: buildSubtree(part.id, parts, rules, system, new Date()),
		// Something would be lost with it.
		used:
			part.usage.distance > 0 ||
			// Listed for its limit alone, too: only a measurement counts.
			part.wear.some((wear) => (wear.latest ?? null) !== null) ||
			own.some((r) => (r.status.last_service_id ?? null) !== null),
		retired: (part.retired_at ?? null) !== null,
		edit:
			action === 'edit'
				? {
						brand: part.brand ?? null,
						model: part.model ?? null,
						initial: { distance: part.initial_distance, movingTime: part.initial_moving_time },
						catalog: catalog.filter((item) => item.type === part.type),
						parent: latest,
						carries: parts.some(
							({ mount }) =>
								mount?.parent_id === part.id &&
								mount.mounted_at === part.mount?.mounted_at &&
								(mount.on_bike_since ?? null) === null
						)
					}
				: null,
		places: action === 'mount' ? mountPlaces(part.type, bikes, parts, types) : [],
		kind,
		pushBack
	};
}

export type PartActionData = Awaited<ReturnType<typeof loadPartAction>>;

const labels: Record<PartAction, string> = {
	service: 'Log service for',
	swap: 'Swap',
	unmount: 'Unmount',
	mount: 'Mount',
	retire: 'Retire',
	delete: 'Delete',
	edit: 'Edit'
};

/** What a form is about on two lines: the most urgent rule, else the distance. */
export function actionHeading(
	{ action, subject, rules }: Pick<PartActionData, 'action' | 'subject' | 'rules'>,
	units: UnitSystem,
	now: Date
): { title: string; subtitle: string; label: string } {
	const urgent = rules
		.filter((rule) => statusOf(rule) !== 'ok')
		.sort((a, b) => b.status.progress - a.status.progress)[0];
	const ridden = `${formatDistance(subject.usage.distance, units)} ridden`;
	const left = urgent === undefined ? null : ruleDetail(urgent, units, now);
	const place = partLabel(subject.type, subject.mount?.slot ?? null).toLowerCase();
	const label = `${labels[action]} ${subject.name}`;
	switch (action) {
		case 'service':
			return {
				label,
				title: subject.name,
				subtitle: urgent === undefined ? ridden : `${ruleAction(urgent.kind)}: ${left ?? ''}`
			};
		case 'swap':
			return { label, title: `Swap ${place}`, subtitle: `${subject.name}, ${left ?? ridden}` };
		case 'mount':
			return { label, title: label, subtitle: [typeLabel(subject.type), ridden].join(', ') };
		case 'retire':
			return { label, title: `Retire ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'delete':
			return { label, title: `Delete ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'edit':
			return { label, title: `Edit ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'unmount':
			return { label, title: `Unmount ${place}`, subtitle: `${subject.name}, ${ridden}` };
	}
}
