import type { components } from '#lib/api/schema.js';
import { daysBetween, formatDistance, formatHours, type UnitSystem } from '#lib/shared/format.js';

type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

export type Status = 'ok' | 'soon' | 'due';

/** Anything with a rule's status: the rule now, or as it was at a ride. */
export type WithStatus = Pick<ServiceRule, 'status'>;

/** Share of an interval from which a rule shows as "Soon" (docs/design-system.md). */
export const soonFrom = 0.8;

/** What a rule asks to record, and the sheet it opens. */
export interface TaskAction {
	/** "Log wax", "Measure", "Swap part" */
	label: string;
	sheet: 'service' | 'swap';
	/** Preselected on the service sheet. */
	kind: ServiceKind | 'measure' | null;
}

/** What a rule asks for, short. */
const actions: Record<ServiceKind, string> = {
	wax: 'Wax',
	lube: 'Lube',
	clean: 'Clean',
	sealant_refresh: 'Top up sealant',
	brake_bleed: 'Bleed',
	pad_check: 'Pad check',
	check: 'Check',
	replace: 'Replace',
	truing: 'Truing',
	hub_service: 'Hub service',
	freehub_service: 'Freehub service',
	overhaul: 'Overhaul',
	lower_leg_service: 'Service lower legs',
	air_can_service: 'Service air can',
	damper_service: 'Full service'
};

/** The word between action and part, where one is needed. */
const joints: Partial<Record<ServiceKind, string>> = {
	sealant_refresh: 'in',
	lower_leg_service: 'of',
	air_can_service: 'of'
};

/** "Wax", "Top up sealant", "Bleed" */
export function ruleAction(kind: ServiceKind): string {
	return actions[kind];
}

/** "Wax Chain B", "Top up sealant in Race King"; a rule on the bike itself has no part. */
export function taskTitle(kind: ServiceKind, part: string | null): string {
	return [actions[kind], part === null ? undefined : joints[kind], part].filter(Boolean).join(' ');
}

export function statusOf(rule: WithStatus): Status {
	if (rule.status.due) {
		return 'due';
	}
	return rule.status.progress >= soonFrom ? 'soon' : 'ok';
}

export const rank: Record<Status, number> = { ok: 0, soon: 1, due: 2 };

export function worst(a: Status, b: Status): Status {
	return rank[a] >= rank[b] ? a : b;
}

/** Buttons say what they record. */
export const logLabels: Record<Exclude<ServiceKind, 'replace'> | 'measure', string> = {
	wax: 'Log wax',
	lube: 'Log lube',
	clean: 'Log cleaning',
	sealant_refresh: 'Log sealant',
	brake_bleed: 'Log bleed',
	pad_check: 'Log check',
	check: 'Log check',
	truing: 'Log truing',
	hub_service: 'Log service',
	freehub_service: 'Log service',
	overhaul: 'Log overhaul',
	lower_leg_service: 'Log service',
	air_can_service: 'Log service',
	damper_service: 'Log service',
	measure: 'Log measurement'
};

/** Measuring settles some rules (chain, rotor), a new part others, a service the rest. */
export function taskAction(
	rule: Pick<ServiceRule, 'kind' | 'deferral' | 'measured_by'>
): TaskAction {
	if (
		rule.deferral === 'measure_instead' &&
		rule.measured_by !== null &&
		rule.measured_by !== undefined
	) {
		return { label: 'Measure', sheet: 'service', kind: 'measure' };
	}
	return rule.kind === 'replace'
		? { label: 'Swap part', sheet: 'swap', kind: null }
		: { label: logLabels[rule.kind], sheet: 'service', kind: rule.kind };
}

/** Share of the rule's interval that is left, 0 to 1. */
export function shareLeft(rule: WithStatus): number {
	return Math.min(Math.max(1 - rule.status.progress, 0), 1);
}

function days(count: number): string {
	return `${String(count)} ${count === 1 ? 'day' : 'days'}`;
}

/** Where a rule stands on the interval that comes due first. */
export interface RuleLeft {
	/** `now` and `today`: reached, but not over by an amount to speak of. */
	state: 'left' | 'over' | 'now' | 'today';
	/** "300 km", "12 h", "3 days" */
	amount: string;
}

/** `null` where nothing is known about the interval. */
export function ruleLeft(rule: WithStatus, units: UnitSystem, now: Date): RuleLeft | null {
	const {
		remaining_distance: distance,
		remaining_moving_time: time,
		due_by: dueBy,
		limiting
	} = rule.status;
	const count = (left: number, format: (amount: number) => string): RuleLeft => {
		const amount = format(Math.abs(left));
		return { state: left > 0 ? 'left' : amount === format(0) ? 'now' : 'over', amount };
	};
	if (limiting === 'distance' && distance !== null && distance !== undefined) {
		return count(distance, (metres) => formatDistance(metres, units));
	}
	if (limiting === 'moving_time' && time !== null && time !== undefined) {
		return count(time, formatHours);
	}
	if (limiting === 'days' && dueBy !== null && dueBy !== undefined) {
		const left = daysBetween(now, new Date(dueBy));
		return left === 0 ? { state: 'today', amount: days(0) } : count(left, days);
	}
	return null;
}

/** "300 km left", "10 km over", "due now"; empty where nothing is known. */
export function ruleDetail(rule: WithStatus, units: UnitSystem, now: Date): string {
	const left = ruleLeft(rule, units, now);
	switch (left?.state) {
		case undefined:
			return '';
		case 'left':
			return `${left.amount} left`;
		case 'over':
			return `${left.amount} over`;
		case 'now':
			return 'due now';
		case 'today':
			return 'due today';
	}
}

/** Orders rules: due, soon, the rest, and the most used up first within each. */
export function byUrgency(a: WithStatus, b: WithStatus): number {
	return rank[statusOf(b)] - rank[statusOf(a)] || b.status.progress - a.status.progress;
}
