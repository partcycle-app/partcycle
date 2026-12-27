import type { components } from '#lib/api/schema.js';
import {
	byUrgency,
	ruleAction,
	ruleDetail,
	ruleLeft,
	shareLeft,
	statusOf,
	type RuleLeft,
	type Status
} from '#lib/service/status.js';
import { partLabel } from '#lib/parts/labels.js';
import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
import { pastTense } from '#lib/service/texts.js';

type ActivityEffects = components['schemas']['ActivityEffects'];
type ComponentType = components['schemas']['ComponentType'];
type PartEffect = components['schemas']['PartEffect'];
type RuleEffect = components['schemas']['RuleEffect'];

/** How much of a rule's interval was used up after a ride; 1 is the limit, more is over it. */
export interface RideShare {
	/** Everything up to and including the ride. */
	used: number;
	/** What the ride added to it. */
	ride: number;
	/** "8%", "<1%"; `null` if the ride added nothing, as where days run out first. */
	label: string | null;
}

/** One part of the bike right after a ride. */
export interface EffectRow {
	id: string;
	/** Rules on the bike itself show as its frame. */
	isBike: boolean;
	type: ComponentType;
	name: string;
	/** "Wax, was 28 km", "Wax, was 16 km. Waxed Nov 20"; what it is for parts without rules. */
	note: string;
	status: Status;
	/** "10 km over", "60 km left"; "1,240 km ridden" for parts without rules. */
	value: string;
	/** Share left of the interval, `null` for parts without rules. */
	left: number | null;
	/** What the ride took of the interval, `null` for parts without rules. */
	share: RideShare | null;
}

export interface RideEffects {
	/** What was due or soon after the ride, filled up with what came closest. */
	first: EffectRow[];
	/** The other parts that counted the ride. */
	rest: EffectRow[];
	/** Parts that do not count this type of ride, e.g. tires indoors. */
	uncounted: EffectRow[];
}

/** So many parts show without unfolding, more if more are due or soon. */
const atLeast = 3;

/** "was 28 km", "was 5 km over", "was due"; empty if the ride made no visible difference. */
function was(before: RuleLeft | null, after: RuleLeft | null): string {
	if (before === null || (before.state === after?.state && before.amount === after.amount)) {
		return '';
	}
	// The number stays with its unit where the line wraps.
	const amount = before.amount.replace(' ', '\u00a0');
	switch (before.state) {
		case 'left':
			return `was ${amount}`;
		case 'over':
			return `was ${amount} over`;
		case 'now':
		case 'today':
			return 'was due';
	}
}

/** Counted in the unit that comes due first after the ride, push-backs included. */
function rideShare({ before, after }: RuleEffect): RideShare {
	const [ridden, earlier, remaining] =
		after.limiting === 'distance'
			? [after.distance, before.distance, after.remaining_distance]
			: [after.moving_time, before.moving_time, after.remaining_moving_time];
	if (after.limiting === 'days' || remaining === null || remaining === undefined) {
		return { used: after.progress, ride: 0, label: null };
	}
	const interval = ridden + remaining;
	const ride = (ridden - earlier) / interval;
	const percent = Math.round(ride * 100);
	return {
		used: ridden / interval,
		ride,
		label: ride <= 0 ? null : percent < 1 ? '<1%' : `${String(percent)}%`
	};
}

function ruleRow(
	rule: RuleEffect,
	units: UnitSystem,
	at: Date,
	now: Date
): Pick<EffectRow, 'note' | 'status' | 'value' | 'left' | 'share'> {
	const after = { status: rule.after };
	const status = statusOf(after);
	const value = ruleDetail(after, units, at);
	const before = ruleLeft({ status: rule.before }, units, at);
	const note = [ruleAction(rule.kind), was(before, ruleLeft(after, units, at))]
		.filter(Boolean)
		.join(', ');
	// An old ride may show something due that has long been done.
	const done =
		status === 'ok' || rule.reset_by === null || rule.reset_by === undefined
			? ''
			: `. ${pastTense[rule.kind]} ${formatShortDate(new Date(rule.reset_by.performed_at), now)}`;
	return { note: note + done, status, value, left: shareLeft(after), share: rideShare(rule) };
}

function effectRow(part: PartEffect, units: UnitSystem, at: Date, now: Date): EffectRow {
	const isBike = part.type === 'bike';
	const base = {
		id: part.id,
		isBike,
		type: part.type,
		name: isBike ? 'Frame' : part.name
	};
	const top = part.rules.toSorted((a, b) => byUrgency({ status: a.after }, { status: b.after }))[0];
	if (top !== undefined) {
		return { ...base, ...ruleRow(top, units, at, now) };
	}
	return {
		...base,
		note: partLabel(part.type, part.slot ?? null),
		status: 'ok',
		value: `${formatDistance(part.usage_after.distance, units)} ridden`,
		left: null,
		share: null
	};
}

const rank: Record<Status, number> = { due: 0, soon: 1, ok: 2 };

/**
 * What a ride did to the parts of its bike, as things stood right after it.
 * Each part shows the rule that was closest to due. `at` is the start of the
 * ride, which days in the answer count up to.
 */
export function buildEffects(
	{ parts }: ActivityEffects,
	units: UnitSystem,
	at: Date,
	now: Date
): RideEffects {
	const shown = parts.filter((part) => part.type !== 'bike' || part.rules.length > 0);
	const row = (part: PartEffect): EffectRow => effectRow(part, units, at, now);
	const counted = shown.filter((part) => (part.counted ?? null) !== null).map(row);
	// Sorting keeps the order of the bike among equals.
	const planned = counted
		.filter((r) => r.left !== null)
		.sort((a, b) => rank[a.status] - rank[b.status] || (a.left ?? 0) - (b.left ?? 0));
	const urgent = planned.filter((r) => r.status !== 'ok').length;
	const cut = Math.max(urgent, atLeast);
	return {
		first: planned.slice(0, cut),
		rest: [...planned.slice(cut), ...counted.filter((r) => r.left === null)],
		uncounted: shown.filter((part) => (part.counted ?? null) === null).map(row)
	};
}
