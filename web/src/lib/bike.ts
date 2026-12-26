import type { components } from './api/schema';
import { formatDistance, type UnitSystem } from './format';
import { drawnAs, type PartOnBike } from './drawn';
import {
	placesOf,
	ruleAction,
	ruleDetail,
	shareLeft,
	statusOf,
	taskAction,
	taskTitle,
	worst,
	type Status,
	type TaskAction,
	type WithStatus
} from './garage';
import { stockFor } from './service';

type Bike = components['schemas']['Bike'];
type BikeDetail = components['schemas']['BikeDetail'];
type Component = components['schemas']['Component'];
type ComponentNode = components['schemas']['ComponentNode'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceRule = components['schemas']['ServiceRule'];

/** Groups of the part tree, in their default order (docs/design-system.md). */
export const groupOrder = [
	'drivetrain',
	'rear_wheel',
	'front_wheel',
	'brakes',
	'suspension',
	'cockpit',
	'frame'
] as const;
export type GroupKey = (typeof groupOrder)[number];

export const groupLabels: Record<GroupKey, string> = {
	drivetrain: 'Drivetrain',
	rear_wheel: 'Rear wheel',
	front_wheel: 'Front wheel',
	brakes: 'Brakes',
	suspension: 'Suspension',
	cockpit: 'Cockpit',
	frame: 'Frame'
};

/**
 * Slots that decide the group of the part in them, wherever they are: the
 * cassette sits on the rear wheel. Parts in other slots go with the part they
 * are mounted on.
 */
export const groupBySlot: Record<string, GroupKey> = {
	chain: 'drivetrain',
	cassette: 'drivetrain',
	bottom_bracket: 'drivetrain',
	rear_wheel: 'rear_wheel',
	front_wheel: 'front_wheel',
	brake_front: 'brakes',
	brake_rear: 'brakes',
	pads_front: 'brakes',
	pads_rear: 'brakes',
	headset: 'cockpit',
	fork: 'suspension',
	rear_shock: 'suspension'
};

const typeLabels: Record<ComponentType, string> = {
	chain: 'Chain',
	cassette: 'Cassette',
	tire: 'Tire',
	rotor: 'Rotor',
	pads: 'Brake pads',
	brake: 'Brake',
	front_wheel: 'Front wheel',
	rear_wheel: 'Rear wheel',
	freehub: 'Freehub',
	bearing: 'Bearing',
	bottom_bracket: 'Bottom bracket',
	headset: 'Headset',
	fork: 'Fork',
	rear_shock: 'Rear shock',
	bike: 'Frame'
};

/** "Chain", "Bottom bracket". */
export function typeLabel(type: ComponentType): string {
	return typeLabels[type];
}

const slotSuffixes: Record<string, string> = {
	bearing_left: 'left',
	bearing_right: 'right',
	brake_front: 'front',
	brake_rear: 'rear',
	pads_front: 'front',
	pads_rear: 'rear'
};

/** "left", "front" for slots a part type has twice, else `null`. */
export function slotSuffix(slot: string): string | null {
	return slotSuffixes[slot] ?? null;
}

/** Type label with the side where a part type sits twice: "Bearing, left". */
export function partLabel(type: ComponentType, slot: string | null): string {
	const suffix = slot === null ? undefined : slotSuffixes[slot];
	return suffix === undefined ? typeLabel(type) : `${typeLabel(type)}, ${suffix}`;
}

export interface PartRow {
	id: string;
	name: string;
	type: ComponentType;
	/** "Chain", "Bearing, left" */
	label: string;
	status: Status;
	/** "Tire: replace" when something is due or soon, "Tire" otherwise. */
	note: string;
	/** "10 km over" or "2,790 km left"; "7,310 km ridden" for parts without rules. */
	value: string;
	/** Share left of the most urgent interval, `null` for parts without rules. */
	left: number | null;
	/** The bike's name in a list over several bikes; `null` in stock. */
	bike?: string | null;
	/** What comes up next, short: "Wax"; `null` for parts without rules. */
	next: string | null;
	/** Metres until the first distance interval is due, `null` without one. */
	remaining: number | null;
	/** Metres ridden on the part. */
	distance: number;
	/** The latest service that one of its rules counts from. */
	lastService: Date | null;
	/** The most urgent rule as a task: "Wax Chain B". */
	task: { title: string; action: TaskAction } | null;
	/** On a bike or wheel, so it can be swapped and unmounted; unset: yes. */
	mounted?: boolean;
	/** The bike itself (rules on the frame) has no part page of its own. */
	isBike: boolean;
	/** Gets maintenance; a rigid fork only has swap and unmount. */
	serviceable: boolean;
	/** In stock and not retired, so it can go on a bike. */
	mountable?: boolean;
	/** Templates to set up in one step while the part has no rule at all. */
	suggested: string[];
}

/** A spot on the bike where a part is missing. */
export interface FreeSlot {
	/** The bike, or the wheel the slot belongs to. */
	parent: string;
	slot: string;
	type: ComponentType;
	/** "Tire", "Brake pads, front" */
	label: string;
}

export interface PartGroup {
	key: GroupKey;
	label: string;
	/** "2 parts" */
	count: string;
	/** The part that comes up first, the count, and how many lack a rule: "Chain B, 2 parts". */
	summary: string;
	/** What is left on that part; "Due" or "2 due" once something is. */
	value: string | null;
	left: number | null;
	rows: PartRow[];
	/** Spots without a part, to fill. */
	free: FreeSlot[];
	status: Status;
	due: number;
	soon: number;
	/** Starts open: something in it needs attention. */
	open: boolean;
}

export interface BikeOverview {
	groups: PartGroup[];
	/** What the drawing can light up. */
	drawn: PartOnBike[];
	/** The most urgent due part, for the due card. */
	next: PartRow | null;
	parts: number;
}

const rank: Record<Status, number> = { ok: 0, soon: 1, due: 2 };

/** Orders rules: due, soon, the rest, and the most used up first within each. */
export function byUrgency(a: WithStatus, b: WithStatus): number {
	return rank[statusOf(b)] - rank[statusOf(a)] || b.status.progress - a.status.progress;
}

/** Parts with rules, what comes up first on top. */
export function byLeft<Row extends PartRow>(rows: Row[]): Row[] {
	return rows
		.filter((r) => r.left !== null)
		.toSorted((a, b) => rank[b.status] - rank[a.status] || (a.left ?? 0) - (b.left ?? 0));
}

type RowOf = (
	id: string,
	name: string,
	type: ComponentType,
	slot: string | null,
	distance: number,
	serviceable?: boolean
) => PartRow;

/**
 * Makes part rows: status and detail from the part's most urgent rule. With
 * `templates`, a part without rules says so.
 */
export function rowBuilder(
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date,
	templates: RuleTemplate[] = []
): { row: RowOf; hasRules: (id: string) => boolean } {
	const rulesByPart = new Map<string, ServiceRule[]>();
	for (const rule of rules) {
		const list = rulesByPart.get(rule.component_id) ?? [];
		list.push(rule);
		rulesByPart.set(rule.component_id, list);
	}

	function row(
		id: string,
		name: string,
		type: ComponentType,
		slot: string | null,
		distance: number,
		serviceable = true
	): PartRow {
		const label = partLabel(type, slot);
		const own = (rulesByPart.get(id) ?? []).toSorted(byUrgency);
		const top = own[0];
		const remaining = own.flatMap((r) => r.status.remaining_distance ?? []);
		const services = own.flatMap((r) =>
			(r.status.last_service_id ?? null) === null ? [] : Date.parse(r.status.counted_from)
		);
		const status = top === undefined ? 'ok' : statusOf(top);
		const suggested =
			top === undefined && serviceable
				? templates
						.filter((template) => template.component_type === type && !template.optional)
						.map((template) => template.key)
				: [];
		return {
			id,
			name,
			type,
			label,
			status,
			note:
				top !== undefined && status !== 'ok'
					? `${label}: ${ruleAction(top.kind).toLowerCase()}`
					: suggested.length > 0
						? `${label}, no reminder`
						: label,
			value:
				top === undefined
					? `${formatDistance(distance, units)} ridden`
					: ruleDetail(top, units, now),
			left: top === undefined ? null : shareLeft(top),
			next: top === undefined ? null : ruleAction(top.kind),
			remaining: remaining.length === 0 ? null : Math.min(...remaining),
			distance,
			lastService: services.length === 0 ? null : new Date(Math.max(...services)),
			task:
				top === undefined
					? null
					: {
							title: taskTitle(top.kind, type === 'bike' ? null : name),
							action: taskAction(top)
						},
			isBike: type === 'bike',
			serviceable,
			suggested
		};
	}

	return { row, hasRules: (id) => (rulesByPart.get(id)?.length ?? 0) > 0 };
}

export interface SubtreeRow extends PartRow {
	/** 0 for parts mounted directly on the part shown. */
	depth: number;
}

/**
 * Everything mounted on part `rootId` (a wheel's tire, cassette, bearings),
 * depth first, urgent parts first among siblings. `parts` is the user's
 * part list; children are found through their current mount.
 */
export function buildSubtree(
	rootId: string,
	parts: Component[],
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date,
	templates: RuleTemplate[] = []
): SubtreeRow[] {
	const { row } = rowBuilder(rules, units, now, templates);
	const children = new Map<string, Component[]>();
	for (const part of parts) {
		const parent = part.mount?.parent_id;
		if (parent !== undefined) {
			children.set(parent, [...(children.get(parent) ?? []), part]);
		}
	}
	const out: SubtreeRow[] = [];
	function walk(id: string, depth: number): void {
		// The bound only guards against bad data (a mount cycle).
		if (depth > 8) {
			return;
		}
		const rows = (children.get(id) ?? []).map((part) => ({
			part,
			row: row(
				part.id,
				part.name,
				part.type,
				part.mount?.slot ?? null,
				part.usage.distance,
				part.serviceable
			)
		}));
		rows.sort((a, b) => rank[b.row.status] - rank[a.row.status]);
		for (const { part, row: r } of rows) {
			out.push({ ...r, depth });
			walk(part.id, depth + 1);
		}
	}
	walk(rootId, 0);
	return out;
}

/**
 * Builds the bike overview: the part tree in groups (urgent groups first,
 * urgent parts first within a group) and where the drawing shows each part.
 * `rules` may contain rules of other bikes; they are ignored. `types` says
 * which slots there are, so the ones without a part can be offered,
 * `templates` which rules, so parts without one can get it.
 */
export function buildOverview(
	bike: BikeDetail,
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date,
	types: ComponentTypeEntry[] = [],
	templates: RuleTemplate[] = []
): BikeOverview {
	const { row, hasRules } = rowBuilder(rules, units, now, templates);

	const rowsByGroup = new Map<GroupKey, PartRow[]>();
	const drawn: PartOnBike[] = [];
	const freeByGroup = new Map<GroupKey, FreeSlot[]>();
	let parts = 0;

	/** Notes the slots of a parent that have no part; `key` is the parent's group. */
	function addFree(
		parent: string,
		parentType: ComponentType,
		mounted: ComponentNode[],
		key: GroupKey | null
	): void {
		for (const slot of types.find((type) => type.key === parentType)?.slots ?? []) {
			const fitsBike =
				slot.bike_types === null ||
				slot.bike_types === undefined ||
				slot.bike_types.some((type) => type === bike.bike_type);
			if (
				!fitsBike ||
				// Few riders track wheel bearings one by one, so a missing one is no gap.
				slot.component_type === 'bearing' ||
				mounted.some((node) => node.mount?.slot === slot.key)
			) {
				continue;
			}
			const rigid = bike.bike_type !== 'hardtail' && bike.bike_type !== 'full_suspension';
			const own =
				slot.key === 'fork' && rigid ? 'frame' : (groupBySlot[slot.key] ?? key ?? 'frame');
			const list = freeByGroup.get(own) ?? [];
			list.push({
				parent,
				slot: slot.key,
				type: slot.component_type,
				label: partLabel(slot.component_type, slot.key)
			});
			freeByGroup.set(own, list);
		}
	}

	/**
	 * Adds a part to group `key`, and what is on it to the same group unless
	 * its slot has a group of its own.
	 */
	function add(node: ComponentNode, key: GroupKey): PartRow {
		const slot = node.mount?.slot ?? null;
		const own = row(node.id, node.name, node.type, slot, node.usage.distance, node.serviceable);
		const rows = rowsByGroup.get(key) ?? [];
		rows.push(own);
		rowsByGroup.set(key, rows);
		parts += 1;
		const side = key === 'front_wheel' ? 'front' : key === 'rear_wheel' ? 'rear' : null;
		const place = drawnAs(node.type, slot, side);
		if (place !== null) {
			drawn.push({ id: node.id, drawn: place, status: own.status });
		}
		addFree(node.id, node.type, node.components, key);
		for (const child of node.components) {
			add(child, groupBySlot[child.mount?.slot ?? ''] ?? key);
		}
		return own;
	}

	addFree(bike.id, 'bike', bike.components, null);
	for (const node of bike.components) {
		const slot = node.mount?.slot ?? '';
		// Parts without maintenance (a rigid fork) belong to the frame.
		const key = node.serviceable ? (groupBySlot[slot] ?? 'frame') : 'frame';
		add(node, key);
	}

	// Rules on the bike itself (e.g. cleaning it) sit in the frame group.
	if (hasRules(bike.id)) {
		const rows = rowsByGroup.get('frame') ?? [];
		rows.unshift(row(bike.id, 'Frame', 'bike', null, bike.usage.distance));
		rowsByGroup.set('frame', rows);
	}

	const groups: PartGroup[] = [];
	for (const key of groupOrder) {
		const rows = rowsByGroup.get(key) ?? [];
		const free = freeByGroup.get(key) ?? [];
		if (rows.length + free.length === 0) {
			continue;
		}
		const indexed = rows.map((r, i) => ({ r, i }));
		indexed.sort((a, b) => rank[b.r.status] - rank[a.r.status] || a.i - b.i);
		const sorted = indexed.map(({ r }) => r);
		const due = rows.filter((r) => r.status === 'due').length;
		const soon = rows.filter((r) => r.status === 'soon').length;
		const status = rows.reduce<Status>((acc, r) => worst(acc, r.status), 'ok');
		const count = [
			rows.length === 0 ? '' : `${String(rows.length)} ${rows.length === 1 ? 'part' : 'parts'}`,
			free.length === 0 ? '' : `${String(free.length)} free`
		]
			.filter(Boolean)
			.join(', ');
		const first = byLeft(rows)[0];
		const without = rows.filter((r) => r.suggested.length > 0).length;
		const group: PartGroup = {
			key,
			label: groupLabels[key],
			count,
			summary: [first?.name, count, without === 0 ? '' : `${String(without)} without a reminder`]
				.filter(Boolean)
				.join(', '),
			value: due === 0 ? (first?.value ?? null) : due === 1 ? 'Due' : `${String(due)} due`,
			left: first?.left ?? null,
			rows: sorted,
			free,
			status,
			due,
			soon,
			open: status !== 'ok'
		};
		groups.push(group);
	}

	const order = new Map(groupOrder.map((key, i) => [key, i]));
	groups.sort(
		(a, b) => rank[b.status] - rank[a.status] || (order.get(a.key) ?? 0) - (order.get(b.key) ?? 0)
	);

	const next = byLeft(groups.flatMap((g) => g.rows).filter((r) => r.status === 'due'))[0] ?? null;

	return { groups, drawn, next, parts };
}

/** A part in the garage's list of what comes up next. */
export interface NextRow extends PartRow {
	bikeId: string | null;
	/** Parts of the same type in stock, for a part to replace soon; else `null`. */
	spares: number | null;
}

/**
 * Every part with rules on any bike, what comes up first on top. A part in
 * stock is only listed while it needs attention.
 */
export function buildNextUp(
	bikes: Bike[],
	parts: Component[],
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date
): NextRow[] {
	const { row, hasRules } = rowBuilder(rules, units, now);
	const placeOf = placesOf(bikes, parts);
	const rows: NextRow[] = [];
	for (const part of parts) {
		if (!hasRules(part.id)) {
			continue;
		}
		const { bike } = placeOf(part.id);
		const slot = part.mount?.slot ?? null;
		const own = row(part.id, part.name, part.type, slot, part.usage.distance, part.serviceable);
		if (bike === null && own.status === 'ok') {
			continue;
		}
		const replace = own.status !== 'ok' && own.task?.action.sheet === 'swap';
		rows.push({
			...own,
			bike: bike?.name ?? null,
			bikeId: bike?.id ?? null,
			mounted: (part.mount ?? null) !== null,
			mountable: (part.mount ?? null) === null,
			spares: replace ? stockFor(part, parts).length : null
		});
	}
	for (const bike of bikes) {
		if (hasRules(bike.id)) {
			const own = row(bike.id, 'Frame', 'bike', null, bike.usage.distance);
			rows.push({ ...own, bike: bike.name, bikeId: bike.id, spares: null });
		}
	}
	return byLeft(rows);
}
