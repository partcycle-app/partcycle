import type { components } from '#lib/api/schema.js';
import {
	byUrgency,
	rank,
	ruleAction,
	ruleDetail,
	shareLeft,
	type Status,
	statusOf,
	type TaskAction,
	taskAction,
	taskTitle
} from '#lib/service/status.js';
import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
import { type GroupKey, partLabel, slotSuffix } from './labels.js';

type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceRule = components['schemas']['ServiceRule'];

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
	/** Share of that interval used, above 1 once it is over; `null` for parts without rules. */
	used: number | null;
	/** The bike's name in a list over several bikes; `null` in stock. */
	bike?: string | null;
	/** What comes up next, short: "Wax"; `null` for parts without rules. */
	next: string | null;
	/** The kind of `next`, for its icon. */
	nextKind: ServiceRule['kind'] | null;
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
	/** It has no rule at all, but there are usual ones for its type. */
	suggested: boolean;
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

/** Parts with rules, what comes up first on top. */
export function byLeft<Row extends PartRow>(rows: Row[]): Row[] {
	return rows
		.filter((r) => r.left !== null)
		.toSorted((a, b) => rank[b.status] - rank[a.status] || (b.used ?? 0) - (a.used ?? 0));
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
			r.status.last_service_id === null ? [] : Date.parse(r.status.counted_from)
		);
		const status = top === undefined ? 'ok' : statusOf(top);
		const suggested =
			top === undefined &&
			serviceable &&
			templates.some((template) => template.component_type === type);
		return {
			id,
			name,
			type,
			label,
			status,
			note:
				top !== undefined && status !== 'ok'
					? `${label}: ${ruleAction(top.kind).toLowerCase()}`
					: suggested
						? `${label}, no reminder`
						: label,
			value:
				top === undefined
					? `${formatDistance(distance, units)} ridden`
					: ruleDetail(top, units, now),
			left: top === undefined ? null : shareLeft(top),
			used: top?.status.progress ?? null,
			next: top === undefined ? null : ruleAction(top.kind),
			nextKind: top?.kind ?? null,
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
	/** The next service: "Top up sealant", "Left, replace" or "No reminder". */
	upNext: string;
}

/** Names the side where a part type sits twice, and what never gets service by its type. */
function upNext(row: PartRow, slot: string | null): string {
	if (!row.serviceable && row.next === null) {
		return row.label;
	}
	const next = row.next ?? 'No reminder';
	const side = slot === null ? null : slotSuffix(slot);
	return side === null
		? next
		: `${side.charAt(0).toUpperCase()}${side.slice(1)}, ${next.toLowerCase()}`;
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
			out.push({ ...r, depth, upNext: upNext(r, part.mount?.slot ?? null) });
			walk(part.id, depth + 1);
		}
	}
	walk(rootId, 0);
	return out;
}
