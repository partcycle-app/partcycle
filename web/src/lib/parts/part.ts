import type { components } from '#lib/api/schema.js';
import {
	soonFrom,
	statusOf,
	taskAction,
	type Status,
	type TaskAction
} from '#lib/service/status.js';
import { formatLimit, formatMeasurement, measurementLabels } from '#lib/service/texts.js';
import { formatMonthYear, formatShortDate } from '#lib/shared/format.js';
import { partLabel } from './labels.js';
import { makeOf } from './part-name.js';

type Component = components['schemas']['Component'];
type Mount = components['schemas']['Mount'];
type ServiceRule = components['schemas']['ServiceRule'];
type Wear = components['schemas']['Wear'];

/** The day a part went on its bike, also if what it hangs on came later. */
export function mountedSince(mount: Pick<Mount, 'mounted_at' | 'on_bike_since'>): Date {
	return new Date(mount.on_bike_since ?? mount.mounted_at);
}

/** What a part is and where, without its model where that is its name: "Chain, KMC X12, on Grinder since Nov 2", or without the day. */
export function partNote(
	part: Component,
	bike: { name: string } | null,
	now: Date,
	withDay = true
): string {
	const mount = part.mount;
	const retired = part.retired_at;
	const since =
		mount === null || !withDay ? '' : ` since ${formatShortDate(mountedSince(mount), now)}`;
	return [
		partLabel(part.type, mount?.slot ?? null),
		makeOf(part) === part.name ? '' : makeOf(part),
		part.purchased_at ? `bought ${formatMonthYear(new Date(part.purchased_at))}` : '',
		retired !== null
			? `retired ${formatShortDate(new Date(retired), now)}`
			: mount === null
				? 'in stock'
				: bike === null
					? `mounted${since}`
					: `on ${bike.name}${since}`
	]
		.filter(Boolean)
		.join(', ');
}

export interface WearRow {
	label: string;
	/** "0.25 %", "Not measured" */
	value: string;
	/** "Limit 0.50 %" */
	note: string;
	/** "Dec 10", `null` if never */
	measured: string | null;
	status: Status;
}

/**
 * One measurement kind of a part. How much is worn counts from a new part (or
 * the first measurement where new parts differ, e.g. pad thickness) to the
 * limit.
 */
export function wearRow(wear: Wear, now: Date): WearRow {
	const { limit, latest } = wear;
	const start = wear.new_value ?? wear.first?.value ?? null;
	const used =
		latest === null || limit === null || start === null || limit === start
			? 0
			: (latest.value - start) / (limit - start);
	return {
		label: measurementLabels[wear.kind],
		value: latest === null ? 'Not measured' : formatMeasurement(wear.kind, latest.value),
		note: limit === null ? 'No limit' : `Limit ${formatLimit(wear.kind, limit)}`,
		measured: latest === null ? null : formatShortDate(new Date(latest.measured_at), now),
		status: wear.worn ? 'due' : used >= soonFrom ? 'soon' : 'ok'
	};
}

export interface RuleTask {
	rule: ServiceRule;
	status: Status;
	/** What settles the rule. */
	action: TaskAction;
}

const urgency = { due: 0, soon: 1, ok: 2 } as const;

/** The rules of a part with what settles them, the most urgent first. */
export function ruleTasks(rules: ServiceRule[]): RuleTask[] {
	return rules
		.map((rule) => ({ rule, status: statusOf(rule), action: taskAction(rule) }))
		.sort(
			(a, b) =>
				urgency[a.status] - urgency[b.status] || b.rule.status.progress - a.rule.status.progress
		);
}
