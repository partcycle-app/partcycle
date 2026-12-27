import type { components } from '#lib/api/schema.js';
import {
	daysBetween,
	formatDays,
	formatDistance,
	formatHours,
	metresPer,
	parseNumber,
	type UnitSystem
} from '#lib/shared/format.js';
import { ruleAction } from './status.js';
import { ruleInterval } from './texts.js';
import { customAmount } from './service.js';

type Interval = components['schemas']['Interval'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type IntervalOption = components['schemas']['IntervalOption'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];
type UpdateRule = components['schemas']['UpdateRule'];

export type IntervalSource = components['schemas']['IntervalSource'];

/** The intervals of a rule or of one of its options. */
type Intervals = Pick<
	IntervalOption,
	'interval_distance' | 'interval_moving_time' | 'interval_days'
>;

export const sourceLabels: Record<IntervalSource, string> = {
	manufacturer: 'Manufacturer',
	partcycle: 'Our recommendation',
	own: 'Your own'
};

/** A recommendation of ours that is not for one brand or model. */
export const generalValue = 'General value';

const fields = {
	distance: 'interval_distance',
	moving_time: 'interval_moving_time',
	days: 'interval_days'
} as const satisfies Record<Interval, keyof Intervals>;

function valueOf(intervals: Intervals, unit: Interval): number | null {
	return intervals[fields[unit]];
}

function same(a: Intervals, b: Intervals): boolean {
	return (Object.keys(fields) as Interval[]).every((unit) => valueOf(a, unit) === valueOf(b, unit));
}

function optionOf(rule: ServiceRule, source: IntervalSource): IntervalOption | undefined {
	return rule.options.find((o) => o.source === source);
}

/** "Every 400 km"; whose interval it is, the card says with an icon. */
export function ruleEvery(rule: ServiceRule, units: UnitSystem): string {
	return `Every ${ruleInterval(rule, units)}`;
}

export interface Choice {
	source: IntervalSource;
	label: string;
	/** "Silca", "General value", "Set by you"; empty where the label says it all. */
	note: string;
	/** "400 km"; `null` where the source has none. */
	value: string | null;
	/** How far away that is: "in 1,300 km", "reached". */
	away?: string;
}

/**
 * What the open card lists. The user's own is always there, to be set. The
 * manufacturer only shows where the part's brand has an interval.
 */
export function ruleChoices(rule: ServiceRule, units: UnitSystem): Choice[] {
	const choices: Choice[] = [];
	const outdated = newerGuidance(rule) !== null;
	for (const source of ['manufacturer', 'partcycle', 'own'] as const) {
		const active = source === rule.interval_source;
		const option = optionOf(rule, source);
		const label = sourceLabels[source];
		if (option === undefined && !active) {
			if (source === 'own') {
				choices.push({ source, label, note: 'Not set yet', value: null });
			}
			continue;
		}
		const note =
			source === 'own'
				? 'Set by you'
				: active && (outdated || option === undefined)
					? 'Earlier value'
					: optionNote(option, active);
		// The rule keeps the values it was given.
		const intervals = active ? rule : option;
		choices.push({ source, label, note, value: ruleInterval(intervals, units) });
	}
	return choices;
}

/**
 * Whose interval it is and for what: "Silca, drip wax". Ours says how far it
 * reaches, "General value for drip wax", and once it is `active` whose work it
 * is based on.
 */
export function optionNote(option: IntervalOption | undefined, active = false): string {
	if (option?.source === 'partcycle') {
		const credit = active && typeof option.credit === 'string' ? `based on ${option.credit}` : '';
		return [reachOf(option), credit].filter(Boolean).join(', ');
	}
	return [option?.maker, formOf(option)].filter(Boolean).join(', ');
}

/** What an interval of ours is for. */
function reachOf(option: IntervalOption): string {
	const form = formOf(option);
	if (option.scope === 'model') {
		return form === '' ? 'For this model' : 'For this product';
	}
	if (option.scope === 'brand') {
		return form === '' ? 'For this brand' : `For ${form} of this brand`;
	}
	return form === '' ? generalValue : `${generalValue} for ${form}`;
}

/** "drip wax" where an interval is only for that form of the product. */
function formOf(option: IntervalOption | undefined): string {
	return option?.product_subtype?.replaceAll('_', ' ') ?? '';
}

/** "Silca recommends every 160 km for drip wax." */
export function guidanceText(option: IntervalOption, units: UnitSystem): string {
	const form = formOf(option);
	const who = typeof option.maker === 'string' ? `${option.maker} recommends` : 'We recommend';
	const every = `${who} every ${ruleInterval(option, units)}`;
	return form === '' ? `${every}.` : `${every} for ${form}.`;
}

/**
 * Whose work the rule's interval is based on, and where to read it; `null` for
 * our own estimates, and while our recommendation is only on offer.
 */
export function creditOf(rule: ServiceRule): { name: string; url: string } | null {
	if (rule.interval_source !== 'partcycle') {
		return null;
	}
	const { credit, source_url: url } = optionOf(rule, 'partcycle') ?? {};
	return typeof credit === 'string' && typeof url === 'string' ? { name: credit, url } : null;
}

/** What the active source says now, where that is not what the rule has. */
export function newerGuidance(rule: ServiceRule): IntervalOption | null {
	const option = optionOf(rule, rule.interval_source);
	return option === undefined || same(option, rule) ? null : option;
}

export interface Mark {
	source: IntervalSource;
	/** Share of the scale, 0 to 1. */
	at: number;
	active: boolean;
	/** Whether there is room for the source's icon above it. */
	icon: boolean;
}

export interface Scale {
	/** Used up since the last service, as a share of the scale. */
	used: number;
	/** Where the active interval ends; beyond it the scale goes on to the longest. */
	due: number;
	marks: Mark[];
}

/** Counted since the last service, and what the rule was pushed back by since. */
function counted(
	{ status }: ServiceRule,
	unit: Interval,
	now: Date
): { used: number; deferred: number } {
	const { deferred } = status;
	switch (unit) {
		case 'distance':
			return { used: status.distance, deferred: deferred.distance };
		case 'moving_time':
			return { used: status.moving_time, deferred: deferred.moving_time };
		case 'days':
			return {
				used: Math.max(daysBetween(new Date(status.counted_from), now), 0),
				deferred: deferred.days
			};
	}
}

/** Closer marks would have their icons on top of each other. */
const iconRoom = 0.1;

/**
 * The bar of a rule, in the unit that comes due first. Intervals in another
 * unit have no place on it. The active mark moves with what it was pushed back.
 */
export function ruleScale(rule: ServiceRule, now: Date): Scale | null {
	const unit = rule.status.limiting;
	const interval = valueOf(rule, unit);
	if (interval === null) {
		return null;
	}
	const { used, deferred } = counted(rule, unit, now);
	const due = interval + deferred;
	const others = rule.options.flatMap((option) => {
		const value = option.source === rule.interval_source ? null : valueOf(option, unit);
		return value === null ? [] : [{ source: option.source, value }];
	});
	return scaleOf(used, { source: rule.interval_source, value: due }, others);
}

/** A bar from zero, with the active mark and the others in the same unit. */
export function scaleOf(
	used: number,
	active: { source: IntervalSource; value: number },
	others: { source: IntervalSource; value: number }[]
): Scale | null {
	const end = Math.max(active.value, used, ...others.map((o) => o.value));
	if (end <= 0) {
		return null;
	}
	const due = active.value;
	const marks: Mark[] = [{ source: active.source, at: due / end, active: true, icon: true }];
	for (const { source, value } of others) {
		const at = value / end;
		const icon = marks.every((mark) => !mark.icon || Math.abs(mark.at - at) >= iconRoom);
		marks.push({ source, at, active: false, icon });
	}
	return { used: used / end, due: due / end, marks };
}

/** "Wax now every 400 km" */
export function switchedText(rule: ServiceRule, units: UnitSystem): string {
	return `${ruleAction(rule.kind)} now every ${ruleInterval(rule, units)}`;
}

/**
 * The request that takes a change back to `before`; `null` where there is
 * none, as a source only hands out its newest values.
 */
export function undoChange(before: ServiceRule): UpdateRule | null {
	if (before.interval_source === 'own') {
		return keepActive(before);
	}
	const option = optionOf(before, before.interval_source);
	return option !== undefined && same(option, before)
		? { interval_source: before.interval_source }
		: null;
}

/** The request that makes the active interval the user's own, whatever its source says later. */
export function keepActive(rule: ServiceRule): UpdateRule {
	return ownIntervals({
		distance: rule.interval_distance,
		moving_time: rule.interval_moving_time,
		days: rule.interval_days
	});
}

/** The request that sets the user's own interval; units left empty are removed. */
export function ownIntervals(values: Partial<Record<Interval, number | null>>): Intervals {
	return {
		interval_distance: values.distance ?? null,
		interval_moving_time: values.moving_time ?? null,
		interval_days: values.days ?? null
	};
}

/** The units a kind of service counts in, the main one first, from `/v1/component-types`. */
export function kindUnits(
	kind: ServiceKind,
	types: Pick<ComponentTypeEntry, 'interval_units'>[]
): Interval[] {
	const known = types.flatMap((type) => type.interval_units);
	return known.find((entry) => entry.service_kind === kind)?.units ?? [];
}

/** What the field for the user's own interval starts with: theirs, or the active one. */
export function ownText(rule: ServiceRule, unit: Interval, units: UnitSystem): string {
	return fieldText(optionOf(rule, 'own') ?? rule, unit, units);
}

/** The fields for an interval in the units `inUnits`, with suggested ones if there are any. */
export function fieldTexts(inUnits: Interval[], suggested: Intervals, units: UnitSystem): OwnTexts {
	return Object.fromEntries(inUnits.map((unit) => [unit, fieldText(suggested, unit, units)]));
}

/** The units there are fields for, in their order. */
export function unitsIn(texts: OwnTexts): Interval[] {
	return Object.keys(texts) as Interval[];
}

function fieldText(intervals: Intervals, unit: Interval, units: UnitSystem): string {
	const value = valueOf(intervals, unit);
	if (value === null) {
		return '';
	}
	switch (unit) {
		case 'distance':
			return String(Math.round(value / metresPer[units]));
		case 'moving_time':
			return String(Math.round(value / 3600));
		case 'days':
			return String(value);
	}
}

/** Reads the field: metres, seconds or days, `null` when empty, `NaN` when not above zero. */
export function parseOwn(text: string, unit: Interval, units: UnitSystem): number | null {
	if (text.trim() === '') {
		return null;
	}
	const amount = customAmount(unit, parseNumber(text) ?? 0, units);
	return amount > 0 ? amount : Number.NaN;
}

/** What the fields for the user's own interval say, one per unit the service counts in. */
export type OwnTexts = Partial<Record<Interval, string>>;

export const intervalProblem = 'Enter a number above zero.';

/** Reads the fields; `null` when all are empty or one is not above zero. */
export function readOwn(
	texts: OwnTexts,
	units: UnitSystem
): Partial<Record<Interval, number>> | null {
	const amounts: Partial<Record<Interval, number>> = {};
	for (const unit of unitsIn(texts)) {
		const amount = parseOwn(texts[unit] ?? '', unit, units);
		if (Number.isNaN(amount)) {
			return null;
		}
		if (amount !== null) {
			amounts[unit] = amount;
		}
	}
	return Object.keys(amounts).length === 0 ? null : amounts;
}

/** "500 km", "50 h", "3 months" */
export function amountText(amount: number, unit: Interval, units: UnitSystem): string {
	switch (unit) {
		case 'distance':
			return formatDistance(amount, units);
		case 'moving_time':
			return formatHours(amount);
		case 'days':
			return formatDays(amount);
	}
}

/** Done every few hundred kilometres; the other kinds after thousands. */
const frequent: ReadonlySet<ServiceKind> = new Set(['wax', 'lube', 'clean', 'pad_check']);

/**
 * Four round values as texts for the field: around `start` (the field's text),
 * or of the size usual for `kind` when it is empty.
 */
export function shortcuts(start: string, unit: Interval, kind: ServiceKind): string[] {
	if (unit === 'days') {
		return ['30', '90', '180', '365'];
	}
	const around = parseNumber(start) ?? 0;
	const usual = unit === 'moving_time' ? 50 : frequent.has(kind) ? 500 : 5000;
	const base = around > 0 ? around : usual;
	const power = 10 ** Math.floor(Math.log10(base / 4));
	const steps = base / 4 / power;
	const step = power * (steps < 1.5 ? 1 : steps < 3.5 ? 2 : steps < 7.5 ? 5 : 10);
	const middle = Math.round(base / step) * step;
	return [-1, 0, 1, 2].map((n) => String(Math.round(middle + n * step)));
}

/** "Due in 180 km" with a new interval; what was ridden since the last service counts. */
export function nextText(
	rule: ServiceRule,
	amount: number,
	unit: Interval,
	units: UnitSystem,
	now: Date
): string {
	const { used, deferred } = counted(rule, unit, now);
	const left = amount + deferred - used;
	return left > 0 ? `Due in ${amountText(left, unit, units)}` : 'Due at once';
}
