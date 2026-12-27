import type { components } from '#lib/api/schema.js';
import { formatDistance, formatShortDate, metresPer, type UnitSystem } from '#lib/shared/format.js';
import { generalValue, scaleOf, sourceLabels, type Choice, type Scale } from './rule-card.js';
import { parseMeasurement } from './service.js';
import { formatLimit } from './texts.js';

type LimitOption = components['schemas']['LimitOption'];
type LimitSource = components['schemas']['LimitSource'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type UpdateWearLimit = components['schemas']['UpdateWearLimit'];
type Wear = components['schemas']['Wear'];

/** Metres ridden and what was measured (or a new part has) then. */
export interface CurvePoint {
	distance: number;
	value: number;
}

/** Where a straight line from the first to the latest value meets the limit. */
export function forecastOf(line: CurvePoint[], limit: number | null): number | null {
	const first = line[0];
	const last = line.at(-1);
	if (first === undefined || last === undefined || limit === null) {
		return null;
	}
	const perMetre = (last.value - first.value) / (last.distance - first.distance);
	const left = (limit - last.value) / perMetre;
	// Not wearing (or measured at the same distance), or there already.
	return Number.isFinite(left) && left > 0 ? last.distance + left : null;
}

/** Rounded to a step in the user's unit: a guess gets no more digits than it is worth. */
function roundTo(step: number, metres: number, units: UnitSystem): number {
	const value = metres / metresPer[units];
	return Math.round(value / step) * step * metresPer[units];
}

/** Where a limit is probably reached, rounded for people. */
export function guessedLimit(forecast: number, units: UnitSystem): number {
	return roundTo(forecast < 1000 * metresPer[units] ? 10 : 100, forecast, units);
}

/** How far that is from `ridden`, rounded; not above zero when it is probably past. */
export function guessedLeft(forecast: number, ridden: number, units: UnitSystem): number {
	return roundTo(10, guessedLimit(forecast, units) - ridden, units);
}

function optionOf(wear: Wear, source: LimitSource): LimitOption | undefined {
	return wear.limits.find((o) => o.source === source);
}

/** The active limit. */
export function activeLimit(wear: Wear): LimitOption | undefined {
	return wear.limit_source === null ? undefined : optionOf(wear, wear.limit_source);
}

/** Whether the latest value is at the limit or past it. */
function reached(wear: Wear, limit: number): boolean {
	const latest = wear.latest?.value;
	return latest !== undefined && (wear.direction === 'grows' ? latest >= limit : latest <= limit);
}

/** From a new part, or else the first measurement, to the latest. */
function lineOf({ new_value: fresh, first, latest }: Wear): CurvePoint[] {
	const start = fresh === null || first?.distance === 0 ? [] : [{ distance: 0, value: fresh }];
	return [...start, ...[first, latest].filter((value) => value !== null)];
}

/** "in 1,300 km", "reached"; empty when nothing can be said. */
function awayText(wear: Wear, limit: number, ridden: number, units: UnitSystem): string {
	if (reached(wear, limit)) {
		return 'reached';
	}
	const forecast = forecastOf(lineOf(wear), limit);
	if (forecast === null) {
		return '';
	}
	const left = guessedLeft(forecast, ridden, units);
	return left > 0 ? `in ${formatDistance(left, units)}` : 'about now';
}

/** "Worn in about 600 km" with a limit that is not set yet. */
export function wornText(wear: Wear, limit: number, ridden: number, units: UnitSystem): string {
	const away = awayText(wear, limit, ridden, units);
	switch (away) {
		case '':
			return '';
		case 'reached':
			return 'Worn at once';
		case 'about now':
			return 'Probably worn by now';
		default:
			return `Worn ${away.replace('in ', 'in about ')}`;
	}
}

/**
 * What the open card lists: the limit of each source, or why there is none.
 * The manufacturer only shows where the part's brand has a limit.
 */
export function limitChoices(
	wear: Wear,
	{
		ridden,
		units,
		now,
		dense = false
	}: {
		/** Metres ridden today. */
		ridden: number;
		units: UnitSystem;
		now: Date;
		/** With less room for notes. */
		dense?: boolean;
	}
): Choice[] {
	return (['manufacturer', 'partcycle', 'own'] as const).flatMap((source) => {
		const option = optionOf(wear, source);
		const label = sourceLabels[source];
		if (option === undefined) {
			if (source === 'manufacturer') {
				return [];
			}
			const note = source === 'own' ? 'Not set yet' : 'No value, go by eye';
			return { source, label, note, value: null };
		}
		return {
			source,
			label,
			note: noteOf(wear, option, now, dense),
			value: formatLimit(wear.kind, option.threshold),
			away: awayText(wear, option.threshold, ridden, units)
		};
	});
}

function noteOf(wear: Wear, option: LimitOption, now: Date, dense: boolean): string {
	switch (option.source) {
		case 'manufacturer':
			if (option.approved_tool) {
				return dense ? 'Approved checker' : `${option.maker ?? ''}, approved checker`;
			}
			return option.maker ?? '';
		case 'partcycle':
			if (option.speeds !== null) {
				return `${generalValue}, ${option.speeds === 'from_11' ? '11-speed and up' : 'up to 10-speed'}`;
			}
			return optionOf(wear, 'manufacturer')?.threshold === option.threshold
				? `${generalValue}, same as the manufacturer`
				: generalValue;
		case 'own':
			return option.set_at === null
				? 'Set by you'
				: `Set on ${formatShortDate(new Date(option.set_at), now)}`;
	}
}

/**
 * The bar of what is measured: it fills with the wear since the part was new,
 * or since the first measurement where new parts differ. `null` without a
 * limit or a value to start from.
 */
export function limitScale(wear: Wear): Scale | null {
	const start = wear.new_value ?? wear.first?.value ?? null;
	const { limit, limit_source: source } = wear;
	if (start === null || limit === null || source === null) {
		return null;
	}
	const gone = (value: number): number =>
		Math.max(wear.direction === 'grows' ? value - start : start - value, 0);
	const used = wear.latest === null ? 0 : gone(wear.latest.value);
	return scaleOf(
		used,
		{ source, value: gone(limit) },
		wear.limits
			.filter((o) => o.source !== source)
			.map((o) => ({ source: o.source, value: gone(o.threshold) }))
	);
}

/** "Limit now 0.50 %" */
export function limitText(wear: Wear): string {
	return wear.limit === null ? 'No limit now' : `Limit now ${formatLimit(wear.kind, wear.limit)}`;
}

/** The request that takes a change of the limit back to `before`. */
export function undoLimit(before: Wear): UpdateWearLimit {
	const own = optionOf(before, 'own');
	if (own !== undefined) {
		return before.limit_source === 'own'
			? { threshold: own.threshold }
			: { source: before.limit_source };
	}
	return before.limit_source === null
		? { threshold: null }
		: { source: before.limit_source, threshold: null };
}

const usualLimits: Record<MeasurementKind, number[]> = {
	chain_elongation: [0.5, 0.6, 0.65, 0.75],
	tread_depth: [0.5, 1, 1.5, 2],
	pad_thickness: [0.5, 0.8, 1, 1.5],
	rotor_thickness: [1.5, 1.55, 1.6, 1.7]
};

/** A limit as its field shows it: "0.65". */
function fieldText(kind: MeasurementKind, limit: number): string {
	return formatLimit(kind, limit).split(' ')[0] ?? '';
}

/** Round values to pick from, as texts for the field. */
export function limitShortcuts(kind: MeasurementKind): string[] {
	return usualLimits[kind].map((limit) => fieldText(kind, limit));
}

/** What the field for the user's own limit starts with: theirs, or the active one. */
export function ownLimitText(wear: Wear): string {
	const limit = optionOf(wear, 'own')?.threshold ?? wear.limit;
	return limit === null ? '' : fieldText(wear.kind, limit);
}

/** Reads the field; `null` when it is empty or not above zero. */
export function parseLimit(text: string): number | null {
	const limit = parseMeasurement(text);
	return limit !== null && limit > 0 ? limit : null;
}
