import type { components } from './api/schema';
import { formatDistance, type UnitSystem } from './format';
import { drawnAs, type PartOnBike } from './drawn';
import {
	ruleAction,
	ruleDetail,
	shareLeft,
	statusOf,
	taskAction,
	taskTitle,
	worst,
	type Status,
	type TaskAction
} from './garage';

type BikeDetail = components['schemas']['BikeDetail'];
type Component = components['schemas']['Component'];
type ComponentNode = components['schemas']['ComponentNode'];
type ComponentType = components['schemas']['ComponentType'];
type ServiceRule = components['schemas']['ServiceRule'];

/** Log entries per page under the drawing on wide screens. */
export const logPageSize = 10;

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

/** Which group a part mounted directly on the bike belongs to, by its slot. */
export const groupBySlot: Record<string, GroupKey> = {
	chain: 'drivetrain',
	bottom_bracket: 'drivetrain',
	rear_wheel: 'rear_wheel',
	front_wheel: 'front_wheel',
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
	pads_front: 'front',
	pads_rear: 'rear'
};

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
	/** The most urgent rule as a task: "Wax Chain B". */
	task: { title: string; action: TaskAction } | null;
	/** The bike itself (rules on the frame) has no part page of its own. */
	isBike: boolean;
	/** Gets maintenance; a rigid fork only has swap and unmount. */
	serviceable: boolean;
}

export interface PartGroup {
	key: GroupKey;
	label: string;
	/** "2 parts" */
	count: string;
	/** The part that comes up first and the count: "Chain B, 2 parts". */
	summary: string;
	/** What is left on that part; "Due" or "2 due" once something is. */
	value: string | null;
	left: number | null;
	rows: PartRow[];
	status: Status;
	due: number;
	soon: number;
	/** Starts open: something in it needs attention. */
	open: boolean;
}

/** A group header (no `part`) or a part row in the part tree. */
export interface TreeTarget {
	group: GroupKey;
	part?: string;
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

function byUrgency(a: ServiceRule, b: ServiceRule): number {
	return rank[statusOf(b)] - rank[statusOf(a)] || b.status.progress - a.status.progress;
}

/** Parts with rules, what comes up first on top. */
function byLeft(rows: PartRow[]): PartRow[] {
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

/** Makes part rows: status and detail from the part's most urgent rule. */
function rowBuilder(
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date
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
		const top = (rulesByPart.get(id) ?? []).toSorted(byUrgency)[0];
		const status = top === undefined ? 'ok' : statusOf(top);
		return {
			id,
			name,
			type,
			label,
			status,
			note:
				top !== undefined && status !== 'ok'
					? `${label}: ${ruleAction(top.kind).toLowerCase()}`
					: label,
			value:
				top === undefined
					? `${formatDistance(distance, units)} ridden`
					: ruleDetail(top, units, now),
			left: top === undefined ? null : shareLeft(top),
			task:
				top === undefined
					? null
					: {
							title: taskTitle(top.kind, type === 'bike' ? null : name),
							action: taskAction(top)
						},
			isBike: type === 'bike',
			serviceable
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
	now: Date
): SubtreeRow[] {
	const { row } = rowBuilder(rules, units, now);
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
 * `rules` may contain rules of other bikes; they are ignored.
 */
export function buildOverview(
	bike: BikeDetail,
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date
): BikeOverview {
	const { row, hasRules } = rowBuilder(rules, units, now);

	const rowsByGroup = new Map<GroupKey, PartRow[]>();
	const drawn: PartOnBike[] = [];
	let parts = 0;

	/**
	 * Adds a part and everything on it to group `key`. A wheel starts its
	 * own group wherever it hangs (the front wheel sits in the fork).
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
		for (const child of node.components) {
			const childSlot = child.mount?.slot ?? '';
			if (childSlot === 'front_wheel' || childSlot === 'rear_wheel') {
				add(child, childSlot);
			} else {
				add(child, key);
			}
		}
		return own;
	}

	for (const node of bike.components) {
		const slot = node.mount?.slot ?? '';
		// Parts without maintenance (a rigid fork) belong to the frame.
		const key = node.serviceable ? (groupBySlot[slot] ?? 'frame') : 'frame';
		add(node, key);
	}

	// Rules on the bike itself (e.g. bleeding brakes) sit in the frame group.
	if (hasRules(bike.id)) {
		const rows = rowsByGroup.get('frame') ?? [];
		rows.unshift(row(bike.id, 'Frame', 'bike', null, bike.usage.distance));
		rowsByGroup.set('frame', rows);
	}

	const groups: PartGroup[] = [];
	for (const key of groupOrder) {
		const rows = rowsByGroup.get(key);
		if (rows === undefined || rows.length === 0) {
			continue;
		}
		const indexed = rows.map((r, i) => ({ r, i }));
		indexed.sort((a, b) => rank[b.r.status] - rank[a.r.status] || a.i - b.i);
		const sorted = indexed.map(({ r }) => r);
		const due = rows.filter((r) => r.status === 'due').length;
		const soon = rows.filter((r) => r.status === 'soon').length;
		const status = rows.reduce<Status>((acc, r) => worst(acc, r.status), 'ok');
		const count = `${String(rows.length)} ${rows.length === 1 ? 'part' : 'parts'}`;
		const first = byLeft(rows)[0];
		const group: PartGroup = {
			key,
			label: groupLabels[key],
			count,
			summary: first === undefined ? count : `${first.name}, ${count}`,
			value: due === 0 ? (first?.value ?? null) : due === 1 ? 'Due' : `${String(due)} due`,
			left: first?.left ?? null,
			rows: sorted,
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

/** Where a part sits in the tree, `null` for a part that isn't on the bike. */
export function findPart(groups: PartGroup[], id: string): TreeTarget | null {
	for (const group of groups) {
		if (group.rows.some((r) => r.id === id)) {
			return { group: group.key, part: id };
		}
	}
	return null;
}

/** The parts a tree target stands for: one part, or all of a group from its header. */
export function partsOf(groups: PartGroup[], target: TreeTarget | null): Set<string> {
	if (target === null) {
		return new Set();
	}
	if (target.part !== undefined) {
		return new Set([target.part]);
	}
	const group = groups.find((g) => g.key === target.group);
	return new Set(group?.rows.map((r) => r.id));
}
