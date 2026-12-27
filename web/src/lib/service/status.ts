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

/**
 * Task titles per service kind. `{part}` is the component's name; rules on a
 * bike itself have no part (the bike's name is in the detail line).
 */
const titles: Record<ServiceKind, string> = {
	wax: 'Wax {part}',
	lube: 'Lube {part}',
	clean: 'Clean {part}',
	sealant_refresh: 'Top up sealant in {part}',
	brake_bleed: 'Bleed {part}',
	pad_check: 'Pad check {part}',
	check: 'Check {part}',
	replace: 'Replace {part}',
	truing: 'Truing {part}',
	hub_service: 'Hub service {part}',
	freehub_service: 'Freehub service {part}',
	overhaul: 'Overhaul {part}',
	lower_leg_service: 'Service lower legs of {part}',
	air_can_service: 'Service air can of {part}',
	damper_service: 'Full service {part}'
};

export function taskTitle(kind: ServiceKind, part: string | null): string {
	const template = titles[kind];
	if (part === null) {
		return template.replace(/\s*((in|of) )?\{part\}/, '');
	}
	return template.replace('{part}', part);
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

/** What a rule asks for, short: "Wax", "Top up sealant", "Bleed". */
export function ruleAction(kind: ServiceKind): string {
	return taskTitle(kind, null);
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

/** What is left or over on the interval that comes due first. */
export function ruleDetail(rule: WithStatus, units: UnitSystem, now: Date): string {
	const {
		remaining_distance: distance,
		remaining_moving_time: time,
		due_by: dueBy,
		limiting
	} = rule.status;
	const say = (left: number, text: string): string =>
		left > 0 ? `${text} left` : text.startsWith('0 ') ? 'due now' : `${text} over`;
	if (limiting === 'distance' && distance !== null && distance !== undefined) {
		return say(distance, formatDistance(Math.abs(distance), units));
	}
	if (limiting === 'moving_time' && time !== null && time !== undefined) {
		return say(time, formatHours(Math.abs(time)));
	}
	if (limiting === 'days' && dueBy !== null && dueBy !== undefined) {
		const left = daysBetween(now, new Date(dueBy));
		return left === 0 ? 'due today' : say(left, days(Math.abs(left)));
	}
	return '';
}

/** Orders rules: due, soon, the rest, and the most used up first within each. */
export function byUrgency(a: WithStatus, b: WithStatus): number {
	return rank[statusOf(b)] - rank[statusOf(a)] || b.status.progress - a.status.progress;
}
