import type { components } from '#lib/api/schema.js';
import { statusOf, taskAction, type Status, type TaskAction } from '#lib/service/status.js';
import { formatMeasurement, measurementLabels } from '#lib/service/texts.js';
import { formatMonthYear, formatShortDate } from '#lib/shared/format.js';
import { partLabel } from './labels.js';

type Component = components['schemas']['Component'];
type Mount = components['schemas']['Mount'];
type ServiceRule = components['schemas']['ServiceRule'];
type Wear = components['schemas']['Wear'];

/** The day a part went on its bike, also if what it hangs on came later. */
export function mountedSince(mount: Pick<Mount, 'mounted_at' | 'on_bike_since'>): Date {
	return new Date(mount.on_bike_since ?? mount.mounted_at);
}

/** What a part is and where: "Chain, KMC X12, on Grinder since Nov 2", or without the day. */
export function partNote(
	part: Component,
	bike: { name: string } | null,
	now: Date,
	withDay = true
): string {
	const mount = part.mount ?? null;
	const retired = part.retired_at ?? null;
	const since =
		mount === null || !withDay ? '' : ` since ${formatShortDate(mountedSince(mount), now)}`;
	return [
		partLabel(part.type, mount?.slot ?? null),
		[part.brand, part.model].filter(Boolean).join(' '),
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
	/** "Limit 0.50 %, Dec 10" */
	note: string;
	/** Share left on the way from new (or first measured) to the limit, `null` if unknown. */
	left: number | null;
	status: Status;
}

/** Share of the wear range from which it shows as "Soon", like service rules. */
const warnShare = 0.8;

/**
 * One measurement kind of a part. What is left counts from a new part (or the
 * first measurement where new parts differ, e.g. pad thickness) to the limit.
 * `null` when there is nothing to show yet.
 */
export function wearRow(wear: Wear, now: Date): WearRow | null {
	const limit = wear.limit ?? null;
	const latest = wear.latest ?? null;
	if (limit === null && latest === null) {
		return null;
	}
	const start = wear.new_value ?? wear.first?.value ?? null;
	const used =
		latest === null || limit === null || start === null || limit === start
			? null
			: (latest.value - start) / (limit - start);
	return {
		label: measurementLabels[wear.kind],
		value: latest === null ? 'Not measured' : formatMeasurement(wear.kind, latest.value),
		note: [
			limit === null ? null : `Limit ${formatMeasurement(wear.kind, limit)}`,
			latest === null ? null : formatShortDate(new Date(latest.measured_at), now)
		]
			.filter((text) => text !== null)
			.join(', '),
		left: used === null ? null : Math.min(Math.max(1 - used, 0), 1),
		status:
			wear.worn || (used !== null && used >= 1)
				? 'due'
				: used !== null && used >= warnShare
					? 'soon'
					: 'ok'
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
