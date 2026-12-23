import type { components } from './api/schema';
import { formatDistance, type UnitSystem } from './format';
import { ruleDetail, statusOf, taskTitle, worst, type Status } from './garage';

type BikeDetail = components['schemas']['BikeDetail'];
type Component = components['schemas']['Component'];
type ComponentNode = components['schemas']['ComponentNode'];
type ComponentType = components['schemas']['ComponentType'];
type ServiceKind = components['schemas']['ServiceKind'];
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

/** What a rule asks for, short: "Wax", "Top up sealant", "Bleed brakes". */
export function ruleAction(kind: ServiceKind): string {
	return taskTitle(kind, null);
}

export interface PartRow {
	id: string;
	name: string;
	type: ComponentType;
	/** "Chain", "Bearing, left" */
	label: string;
	status: Status;
	/** "Wax · 10 km overdue" for a due part, "Rotor · 7,310 km" otherwise. */
	detail: string;
	/** The rule that decides the status, `null` for parts without rules. */
	ruleId: string | null;
	/** Service kind of that rule, for "Log service" with it preselected. */
	kind: ServiceKind | null;
	/** The bike itself (rules on the frame) has no part page of its own. */
	isBike: boolean;
	/** Gets maintenance; a rigid fork only has swap and unmount. */
	serviceable: boolean;
}

export interface PartGroup {
	key: GroupKey;
	label: string;
	/** "DT 1800" for a wheel, "3 parts" otherwise. */
	summary: string;
	rows: PartRow[];
	status: Status;
	due: number;
	soon: number;
	/** Starts open: something in it needs attention. */
	open: boolean;
}

export type MarkerTarget = { part: string } | { group: GroupKey };

export interface Marker {
	/** Anchor name on the drawing, see drawings.ts. */
	anchor: Anchor;
	status: Status;
	/** Pill text for Soon and Due: "Chain due", "Tire soon +1". */
	text: string;
	/** "Chain B: due, wax", read out instead of the pill. */
	label: string;
	target: MarkerTarget;
}

export type Anchor =
	| 'chain'
	| 'bottom_bracket'
	| 'headset'
	| 'pads_front'
	| 'pads_rear'
	| 'front_wheel'
	| 'rear_wheel'
	| 'fork'
	| 'rear_shock';

/** A group header (no `part`) or a part row in the part tree. */
export interface TreeTarget {
	group: GroupKey;
	part?: string;
}

export interface BikeOverview {
	groups: PartGroup[];
	markers: Marker[];
	parts: number;
}

const rank: Record<Status, number> = { ok: 0, soon: 1, due: 2 };

function byUrgency(a: ServiceRule, b: ServiceRule): number {
	return rank[statusOf(b)] - rank[statusOf(a)] || b.status.progress - a.status.progress;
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
		const detail =
			top !== undefined && status !== 'ok'
				? `${ruleAction(top.kind)} · ${ruleDetail(top, units, now)}`
				: `${label} · ${formatDistance(distance, units)}`;
		return {
			id,
			name,
			type,
			label,
			status,
			detail,
			ruleId: top?.id ?? null,
			kind: top?.kind ?? null,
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
 * urgent parts first within a group) and the markers on the drawing.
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
	const summaries = new Map<GroupKey, string>();
	const markers: Marker[] = [];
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
		for (const child of node.components) {
			const childSlot = child.mount?.slot ?? '';
			if (childSlot === 'front_wheel' || childSlot === 'rear_wheel') {
				summaries.set(childSlot, child.name);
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
		if (key === 'front_wheel' || key === 'rear_wheel') {
			summaries.set(key, node.name);
		}
		const own = add(node, key);
		if (isAnchor(slot) && slot !== 'front_wheel' && slot !== 'rear_wheel' && own.serviceable) {
			markers.push(partMarker(slot, own));
		}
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
		const group: PartGroup = {
			key,
			label: groupLabels[key],
			summary: summaries.get(key) ?? count,
			rows: sorted,
			status,
			due,
			soon,
			open: status !== 'ok'
		};
		groups.push(group);
		if (key === 'front_wheel' || key === 'rear_wheel') {
			markers.push(groupMarker(key, group));
		}
	}

	const order = new Map(groupOrder.map((key, i) => [key, i]));
	groups.sort(
		(a, b) => rank[b.status] - rank[a.status] || (order.get(a.key) ?? 0) - (order.get(b.key) ?? 0)
	);

	return { groups, markers, parts };
}

const anchors = new Set<string>([
	'chain',
	'bottom_bracket',
	'headset',
	'pads_front',
	'pads_rear',
	'front_wheel',
	'rear_wheel',
	'fork',
	'rear_shock'
]);

function isAnchor(slot: string): slot is Anchor {
	return anchors.has(slot);
}

const statusWords: Record<Status, string> = { ok: 'OK', soon: 'soon', due: 'due' };

/** Short name for a pill: "Chain", "Pads" ("Brake pads" is too long). */
function pillName(label: string): string {
	return label.replace(/^Brake pads/, 'Pads').replace(/, .*$/, '');
}

function partMarker(anchor: Anchor, row: PartRow): Marker {
	const action =
		row.kind === null || row.status === 'ok' ? '' : `, ${ruleAction(row.kind).toLowerCase()}`;
	return {
		anchor,
		status: row.status,
		text: `${pillName(row.label)} ${statusWords[row.status]}`,
		label: `${row.name}: ${statusWords[row.status]}${action}`,
		target: { part: row.id }
	};
}

function groupMarker(key: 'front_wheel' | 'rear_wheel', group: PartGroup): Marker {
	const urgent = group.rows.filter((r) => r.status !== 'ok');
	const first = urgent[0];
	if (first === undefined) {
		return {
			anchor: key,
			status: 'ok',
			text: `${group.label} OK`,
			label: `${group.label}: OK`,
			target: { group: key }
		};
	}
	const more = urgent.length - 1;
	const name = pillName(first.label);
	return {
		anchor: key,
		status: group.status,
		text:
			more > 0
				? `${name} ${statusWords[first.status]} +${String(more)}`
				: `${name} ${statusWords[first.status]}`,
		label:
			`${group.label}: ${name.toLowerCase()} ${statusWords[first.status]}` +
			(more > 0 ? ` and ${String(more)} more ${more === 1 ? 'part' : 'parts'}` : '') +
			'. Jumps to it in the parts list',
		target: { group: key }
	};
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

/**
 * Markers on the drawing that stand for a tree target: the part's own
 * marker, or the wheel marker for anything on a wheel. A group header
 * lights up every marker of its parts.
 */
export function markersOf(overview: BikeOverview, target: TreeTarget | null): Set<Anchor> {
	const out = new Set<Anchor>();
	if (target === null) {
		return out;
	}
	const group = overview.groups.find((g) => g.key === target.group);
	const parts = new Set(
		target.part === undefined ? (group?.rows.map((r) => r.id) ?? []) : [target.part]
	);
	for (const marker of overview.markers) {
		const hit =
			'part' in marker.target
				? parts.has(marker.target.part)
				: marker.target.group === target.group;
		if (hit) {
			out.add(marker.anchor);
		}
	}
	return out;
}

/** The tree target a marker stands for: its part, or the wheel's group. */
export function targetOf(overview: BikeOverview, marker: Marker): TreeTarget | null {
	if ('group' in marker.target) {
		return { group: marker.target.group };
	}
	return findPart(overview.groups, marker.target.part);
}
