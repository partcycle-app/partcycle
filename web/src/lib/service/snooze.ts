/**
 * "Remind me later" from a notification (the email's link): what the sheet
 * lists and when it can remind again.
 */
import type { components } from '#lib/api/schema.js';
import { ruleAction } from './status.js';
import {
	formatDistance,
	formatHours,
	formatShortDate,
	type UnitSystem
} from '#lib/shared/format.js';
import { formatMeasurement, measurementLabels } from './texts.js';

type Notification = components['schemas']['Notification'];
type DueItem = components['schemas']['DueItem'];

/** One thing the notification is about, to keep or drop from the reminder. */
export interface SnoozeItem {
	/** What `items` of the snooze request takes for it. */
	id: string;
	/** "Chain B, wax" */
	title: string;
	/** "10 km over" */
	detail: string;
}

function plural(n: number, one: string, many: string): string {
	return `${String(n)} ${n === 1 ? one : many}`;
}

/** How far past its interval a due rule is, on the interval that made it due. */
export function overdue(item: DueItem, units: UnitSystem): string {
	const over: [number | null | undefined, number, (n: number) => string][] = [
		[item.interval_distance, item.distance, (n) => formatDistance(n, units)],
		[item.interval_moving_time, item.moving_time, formatHours],
		[item.interval_days, item.days, (n) => plural(n, 'day', 'days')]
	];
	for (const [interval, used, format] of over) {
		if (interval !== null && interval !== undefined && used >= interval) {
			return used === interval ? 'due now' : `${format(used - interval)} over`;
		}
	}
	return 'due';
}

export function snoozeItems(content: Notification, units: UnitSystem, now: Date): SnoozeItem[] {
	switch (content.kind) {
		case 'service_due':
			return content.items.map((item) => ({
				id: item.rule_id,
				title: `${item.component}, ${ruleAction(item.kind).toLowerCase()}`,
				detail: overdue(item, units)
			}));
		case 'part_worn':
			return content.items.map((item) => ({
				id: item.component_id,
				title: `${item.component}, replace`,
				detail: `${measurementLabels[item.measurement]} ${formatMeasurement(item.measurement, item.value)}`
			}));
		case 'activity_conflicts':
			return content.items.map((item) => ({
				id: item.conflict_id,
				title: item.name ?? 'Ride',
				detail: `${formatShortDate(new Date(item.started_at), now)}, ${formatDistance(item.distance, units)}`
			}));
		case 'import_finished':
			return [];
	}
}

/** "Which parts?" or "Which rides?" */
export function itemsQuestion(content: Notification): string {
	return content.kind === 'activity_conflicts' ? 'Which rides?' : 'Which parts?';
}

/** What stays as it is while the reminder waits. */
export function staysNote(content: Notification): string {
	switch (content.kind) {
		case 'service_due':
			return 'the parts stay due';
		case 'part_worn':
			return 'the parts stay worn';
		case 'activity_conflicts':
		case 'import_finished':
			return 'the rides stay to resolve';
	}
}

/** The API takes 15 minutes to 30 days ahead. */
export const minAhead = 15 * 60_000;
export const maxAhead = 30 * 86_400_000;

export interface SnoozePreset {
	key: string;
	label: string;
	until: Date;
}

/** Days ahead at 08:00 local time. */
function morning(now: Date, days: number): Date {
	const date = new Date(now);
	date.setDate(date.getDate() + days);
	date.setHours(8, 0, 0, 0);
	return date;
}

/** The email presets: tomorrow, in 3 days and in a week, each at 08:00. */
export function snoozePresets(now: Date): readonly [SnoozePreset, ...SnoozePreset[]] {
	return [
		{ key: 'tomorrow', label: 'Tomorrow', until: morning(now, 1) },
		{ key: '3d', label: 'In 3 days', until: morning(now, 3) },
		{ key: '1w', label: 'In 1 week', until: morning(now, 7) }
	] as const;
}

/** Whether the API takes `until` as the time to remind again. */
export function validUntil(until: Date, now: Date): boolean {
	const ahead = until.getTime() - now.getTime();
	return ahead >= minAhead && ahead <= maxAhead;
}

const time = new Intl.DateTimeFormat('en-US', {
	hour: '2-digit',
	minute: '2-digit',
	hourCycle: 'h23'
});
const weekday = new Intl.DateTimeFormat('en-US', { weekday: 'short' });
const weekdayDate = new Intl.DateTimeFormat('en-US', {
	weekday: 'short',
	month: 'short',
	day: 'numeric'
});

/** "Sat 08:00" within the next six days, "Sat, Jan 3 08:00" later, local time. */
export function formatWhen(until: Date, now: Date): string {
	const days = (morning(until, 0).getTime() - morning(now, 0).getTime()) / 86_400_000;
	const day = Math.round(days) < 7 ? weekday.format(until) : weekdayDate.format(until);
	return `${day} ${time.format(until)}`;
}

/** Only the ticked items, or all (`undefined`) when every one is ticked. */
export function chosenItems(all: SnoozeItem[], ticked: string[]): string[] | undefined {
	return all.every((item) => ticked.includes(item.id)) ? undefined : ticked;
}
