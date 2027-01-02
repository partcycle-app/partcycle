import type { components } from '#lib/api/schema.js';
import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
import { sourceLabels } from '#lib/service/rule-card.js';
import { ruleAction, statusOf, type Status } from '#lib/service/status.js';
import { riddenAt, type PartLife } from './part-life.js';
import type { PartView } from './part-page.js';
import {
	formatLimit,
	formatMeasurement,
	measurementLabels,
	pastTense
} from '#lib/service/texts.js';
import { forecastOf, guessedLeft, guessedLimit, type CurvePoint } from '#lib/service/wear-limit.js';

type ComponentType = components['schemas']['ComponentType'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type ServiceKind = components['schemas']['ServiceKind'];
type Wear = components['schemas']['Wear'];

export interface MeasuredPoint extends CurvePoint {
	at: Date;
}

/** A limit the part could use instead. */
export interface OtherLimit {
	value: number;
	/** "Our recommendation, reached at about 2,500 km" */
	label: string;
	/** "Recommended", where there is less room. */
	name: string;
}

/** One row below the curve: a kind of service. */
interface ServiceRow {
	/** "Wax" */
	label: string;
	/** "Waxed" */
	done: string;
	at: { distance: number; at: Date }[];
	due: number | null;
}

export interface WearCurve {
	kind: MeasurementKind;
	/** "Elongation" */
	label: string;
	/** "Worn at about 2,200 km"; empty when nothing can be said. */
	note: string;
	/** "960 km from now" after the note, or how to find out; can be empty. */
	away: string;
	/** The value a new part starts with, where that is fixed. */
	start: CurvePoint | null;
	/** By distance. */
	measured: MeasuredPoint[];
	/** The active limit. */
	limit: number | null;
	/** "Limit, manufacturer" */
	limitLabel: string;
	/** The limits that are not active. */
	otherLimits: OtherLimit[];
	/** Metres ridden today, or when it was retired. */
	now: number;
	retired: boolean;
	/** Where the limit is reached if it goes on like this, in metres. */
	forecast: number | null;
	/** One row per kind of service, the most frequent first. */
	services: ServiceRow[];
	/** From where to where it was ridden on which bike, and since when if that is known. */
	bikes: { name: string; from: number; to: number; since: Date | null }[];
	/** Example data, shown until something is measured. */
	example: boolean;
}

/** What is measured on a part of this type without a service. */
const measuredOn: Partial<Record<ComponentType, MeasurementKind>> = {
	chain: 'chain_elongation',
	tire: 'tread_depth',
	rotor: 'rotor_thickness'
};

/** More rows would push the history off the screen. */
const serviceRows = 2;

function noteOf(
	curve: Pick<WearCurve, 'measured' | 'limit' | 'now' | 'forecast'>,
	worn: boolean,
	units: UnitSystem
): Pick<WearCurve, 'note' | 'away'> {
	if (worn) {
		return { note: 'Worn out', away: '' };
	}
	if (curve.forecast === null) {
		// A single value of a part whose new value is unknown.
		const again = curve.measured.length === 1 && curve.limit !== null;
		return { note: '', away: again ? 'Measure again later to see when it is worn' : '' };
	}
	const guess = guessedLimit(curve.forecast, units);
	const left = guessedLeft(curve.forecast, curve.now, units);
	return left <= 0
		? { note: 'Probably worn by now', away: '' }
		: {
				note: `Worn at about ${formatDistance(guess, units)}`,
				away: `${formatDistance(left, units)} from now`
			};
}

/** Where the line first meets a limit, on what was measured or straight on from it. */
function meets(line: CurvePoint[], limit: number): number | null {
	for (const [i, to] of line.entries()) {
		const from = line[i - 1];
		if (from !== undefined && from.value !== to.value) {
			const share = (limit - from.value) / (to.value - from.value);
			if (share >= 0 && share <= 1) {
				return from.distance + (to.distance - from.distance) * share;
			}
		}
	}
	return forecastOf(line, limit);
}

/** The limits next to the active one; one line for those of the same value. */
function otherLimits(
	wear: Wear | undefined,
	line: CurvePoint[],
	retired: boolean,
	units: UnitSystem
): OtherLimit[] {
	const others: OtherLimit[] = [];
	for (const { source, threshold } of wear?.limits ?? []) {
		if (threshold === wear?.limit || others.some((other) => other.value === threshold)) {
			continue;
		}
		const at = retired ? null : meets(line, threshold);
		others.push({
			value: threshold,
			name: source === 'partcycle' ? 'Recommended' : sourceLabels[source],
			label:
				at === null
					? sourceLabels[source]
					: `${sourceLabels[source]}, reached at about ${formatDistance(guessedLimit(at, units), units)}`
		});
	}
	return others;
}

/**
 * Wear over the distance ridden, for parts that are measured. Without a
 * measurement it is an example of what will be there; `null` for parts where
 * there is nothing to measure.
 */
export function wearCurve(view: PartView, life: PartLife, units: UnitSystem): WearCurve | null {
	const { part } = view;
	const usual = measuredOn[part.type];
	const wear = part.wear.find((w) => w.kind === usual) ?? part.wear.find((w) => w.latest !== null);
	const kind = usual ?? wear?.kind;
	if (kind === undefined) {
		return null;
	}
	const measured = view.measurements
		.filter((m) => m.kind === kind)
		.flatMap((m) => {
			const distance = riddenAt(life, new Date(m.measured_at));
			return distance === null ? [] : [{ distance, value: m.value, at: new Date(m.measured_at) }];
		})
		.sort((a, b) => a.distance - b.distance || a.at.getTime() - b.at.getTime());
	if (measured.length === 0) {
		// Nothing will be measured any more on a part that is gone.
		const can = part.serviceable && part.retired_at === null;
		return can ? exampleCurve(kind) : null;
	}

	const fresh = wear?.new_value ?? null;
	const start =
		fresh === null || measured[0]?.distance === 0 ? null : { distance: 0, value: fresh };
	const limit = wear?.limit ?? null;
	const now = part.usage.distance;
	const worn = wear?.worn ?? false;
	const retired = part.retired_at !== null;
	const line = start === null ? measured : [start, ...measured];
	const forecast = worn || retired ? null : forecastOf(line, limit);
	return {
		kind,
		label: measurementLabels[kind],
		...(retired ? { note: '', away: '' } : noteOf({ measured, limit, now, forecast }, worn, units)),
		start,
		measured,
		limit,
		limitLabel:
			wear === undefined || wear.limit_source === null
				? 'Limit'
				: `Limit, ${sourceLabels[wear.limit_source].toLowerCase()}`,
		otherLimits: otherLimits(wear, line, retired, units),
		now,
		retired,
		forecast,
		services: servicesOf(view, life),
		bikes: life.bikes.flatMap(({ bike, from, until }) => {
			const begin = from === null ? 0 : riddenAt(life, from);
			const end = until === null ? now : riddenAt(life, until);
			return begin === null || end === null || end <= begin
				? []
				: [{ name: bike, from: begin, to: end, since: from }];
		}),
		example: false
	};
}

function servicesOf(view: PartView, life: PartLife): WearCurve['services'] {
	const needsIt: Status[] = ['due', 'soon'];
	const rows = new Map<ServiceKind, ServiceRow>();
	const row = (kind: ServiceKind): ServiceRow => {
		const known = rows.get(kind) ?? {
			label: ruleAction(kind),
			done: pastTense[kind],
			at: [],
			due: null
		};
		rows.set(kind, known);
		return known;
	};
	for (const service of view.services) {
		const at = new Date(service.performed_at);
		const distance = riddenAt(life, at);
		if (distance !== null) {
			row(service.kind).at.push({ distance, at });
		}
	}
	for (const rule of view.rules) {
		const left = rule.status.remaining_distance;
		if (left !== null && needsIt.includes(statusOf(rule))) {
			row(rule.kind).due = Math.max(view.part.usage.distance + left, 0);
		}
	}
	return [...rows.values()]
		.sort((a, b) => Number(b.due !== null) - Number(a.due !== null) || b.at.length - a.at.length)
		.slice(0, serviceRows);
}

const examples: Record<MeasurementKind, { values: number[]; limit: number; fresh: number }> = {
	chain_elongation: { fresh: 0, values: [0.1, 0.17, 0.27], limit: 0.5 },
	tread_depth: { fresh: 3, values: [2.6, 2.3, 1.9], limit: 1 },
	rotor_thickness: { fresh: 1.8, values: [1.75, 1.7, 1.65], limit: 1.5 },
	pad_thickness: { fresh: 4, values: [3.3, 2.7, 2], limit: 0.5 }
};

/** Made-up data that shows what measuring brings. */
export function exampleCurve(kind: MeasurementKind): WearCurve {
	const { values, limit, fresh } = examples[kind];
	const start = { distance: 0, value: fresh };
	const measured = values.map((value, i) => ({
		distance: (i + 1) * 400_000,
		value,
		at: new Date(0)
	}));
	return {
		kind,
		label: measurementLabels[kind],
		note: '',
		away: '',
		start,
		measured,
		limit,
		limitLabel: 'Limit',
		otherLimits: [],
		now: 1_300_000,
		retired: false,
		forecast: forecastOf([start, ...measured], limit),
		services: [],
		bikes: [],
		example: true
	};
}

/** About `count` round steps between two values, both ends included if they are round. */
export function ticks(from: number, to: number, count: number): number[] {
	const span = to - from;
	if (!(span > 0)) {
		return [];
	}
	const rough = span / count;
	const power = 10 ** Math.floor(Math.log10(rough));
	const step = ([1, 2, 5].find((n) => n * power >= rough) ?? 10) * power;
	const first = Math.ceil(from / step - 1e-9);
	const last = Math.floor(to / step + 1e-9);
	return Array.from({ length: last - first + 1 }, (_, i) =>
		Number(((first + i) * step).toPrecision(12))
	);
}

/** What the axes cover: metres to the right, values upwards. */
export function curveRange(curve: WearCurve): { distance: number; low: number; high: number } {
	const line = measuredLine(curve);
	const reached = Math.max(curve.now, ...line.map((p) => p.distance), 1000);
	// A limit far away would squeeze what was measured into a corner.
	const distance = 1.08 * Math.max(reached * 1.05, Math.min(curve.forecast ?? 0, reached * 3));
	const values = [
		...line.map((p) => p.value),
		...(curve.limit === null ? [] : [curve.limit]),
		...curve.otherLimits.map((other) => other.value)
	];
	const low = Math.min(...values);
	const high = Math.max(...values);
	const room = (high - low || Math.abs(high) || 1) * 0.12;
	return { distance, low: low === 0 ? 0 : Math.max(low - room, 0), high: high + room };
}

/** The solid line: from a new part, where that is known, over what was measured. */
export function measuredLine({ start, measured }: WearCurve): CurvePoint[] {
	return [...(start === null ? [] : [start]), ...measured];
}

/** The dashed part: straight on to the limit, or to the edge if that is further away. */
export function lineAhead(
	{ measured, limit, forecast }: WearCurve,
	edge: number
): { reached: boolean; to: CurvePoint } | null {
	const last = measured.at(-1);
	if (last === undefined || forecast === null || limit === null) {
		return null;
	}
	const reached = forecast <= edge;
	const share = reached ? 1 : (edge - last.distance) / (forecast - last.distance);
	return {
		reached,
		to: {
			distance: Math.min(forecast, edge),
			value: last.value + (limit - last.value) * share
		}
	};
}

/** Where the line is at a distance, only to draw there; its ends go on level. */
export function heightAt(line: CurvePoint[], distance: number): number | null {
	const next = line.findIndex((p) => p.distance >= distance);
	const to = line[next] ?? line.at(-1);
	const from = line[next - 1];
	if (to === undefined || from === undefined || to.distance === from.distance) {
		return to?.value ?? null;
	}
	const share = (distance - from.distance) / (to.distance - from.distance);
	return from.value + (to.value - from.value) * share;
}

/** Values close together would print over each other; the latest always has its label. */
export function labelledPoints(
	measured: MeasuredPoint[],
	x: (metres: number) => number
): MeasuredPoint[] {
	const shown: MeasuredPoint[] = [];
	for (const point of measured.toReversed()) {
		const next = shown.at(-1);
		if (next === undefined || x(next.distance) - x(point.distance) >= 44) {
			shown.push(point);
		}
	}
	return shown;
}

/** What a text or a mark takes up: left, right, top and bottom. */
export type Box = [left: number, right: number, top: number, bottom: number];

export function isFree([l, r, t, b]: Box, taken: Box[]): boolean {
	return taken.every(([l2, r2, t2, b2]) => r < l2 || r2 < l || b < t2 || b2 < t);
}

/** The curve in words, for those who do not see it. */
export function curveSummary(curve: WearCurve, units: UnitSystem): string {
	const { kind, label, measured, limit, otherLimits: others } = curve;
	return [
		`${label} over the distance ridden`,
		...measured.map(
			(p) => `${formatMeasurement(kind, p.value)} at ${formatDistance(p.distance, units)}`
		),
		limit === null ? '' : `limit ${formatLimit(kind, limit)}`,
		...others.map((other) => `${formatLimit(kind, other.value)} ${other.label}`)
	]
		.filter(Boolean)
		.join(', ');
}

/** A place on the curve where something can be read. */
export interface CurveStop {
	/** Metres, where it is drawn. */
	distance: number;
	/** "1,110 km", or "About 2,200 km" for a guess. */
	title: string;
	/** The bike it was on, empty when that is not clear. */
	bike: string;
	/** What was measured there; several values if measured again without a ride between. */
	values: number[];
	/** What happened there. */
	lines: { text: string; at: Date | null }[];
}

/**
 * Everything on the curve that can be read, by distance. What happened at the
 * same distance is one stop, such as a chain measured while it was waxed.
 */
export function curveStops(curve: WearCurve, units: UnitSystem): CurveStop[] {
	const { kind, label, start, measured, limit, now, forecast } = curve;
	const stops = new Map<number, CurveStop>();
	const stop = (distance: number): CurveStop => {
		const known = stops.get(distance) ?? {
			distance,
			title: formatDistance(distance, units),
			bike: bikeOf(curve, distance),
			values: [],
			lines: []
		};
		stops.set(distance, known);
		return known;
	};
	const value = (n: number): string => `${label} ${formatMeasurement(kind, n)}`;

	if (start !== null) {
		stop(start.distance).lines.push({ text: `New, ${value(start.value).toLowerCase()}`, at: null });
	}
	for (const point of measured) {
		const { values, lines } = stop(point.distance);
		values.push(point.value);
		lines.push({ text: value(point.value), at: point.at });
	}
	for (const { done, at } of curve.services) {
		for (const service of at) {
			stop(service.distance).lines.push({ text: done, at: service.at });
		}
	}
	for (const bike of curve.bikes) {
		if (bike.since !== null) {
			stop(bike.from).lines.push({ text: `Mounted on ${bike.name}`, at: bike.since });
		}
	}
	for (const service of curve.services) {
		if (service.due !== null) {
			stop(service.due).lines.push({ text: `${service.label} due`, at: null });
		}
	}

	const last = measured.at(-1);
	// Between the last value and the limit, on the dashed line.
	const guess =
		last !== undefined &&
		limit !== null &&
		forecast !== null &&
		last.distance < now &&
		now < forecast
			? last.value + ((limit - last.value) * (now - last.distance)) / (forecast - last.distance)
			: null;
	const today = curve.retired ? 'Retired' : 'Now';
	stop(now).lines.push({
		text: guess === null ? today : `${today}, probably ${formatMeasurement(kind, guess)}`,
		at: null
	});

	const all = [...stops.values()];
	if (forecast !== null && limit !== null && forecast <= curveRange(curve).distance) {
		all.push({
			distance: forecast,
			title: `About ${formatDistance(guessedLimit(forecast, units), units)}`,
			bike: '',
			values: [],
			lines: [{ text: `Limit of ${formatLimit(kind, limit)} reached`, at: null }]
		});
	}
	return all.sort((a, b) => a.distance - b.distance);
}

/** Where one bike follows another, "Mounted on" says it instead. */
function bikeOf(curve: WearCurve, distance: number): string {
	const names = new Set(
		curve.bikes.filter((b) => b.from <= distance && distance <= b.to).map((b) => b.name)
	);
	const starts = curve.bikes.some((b) => b.since !== null && b.from === distance);
	return names.size === 1 && !starts ? ([...names][0] ?? '') : '';
}

/** The index of the stop closest to a distance, -1 without stops. */
export function nearestStop(stops: CurveStop[], distance: number): number {
	const away = (i: number): number => Math.abs((stops[i]?.distance ?? Infinity) - distance);
	return stops.reduce((best, _, i) => (best < 0 || away(i) < away(best) ? i : best), -1);
}

/** Two lines of text above the curve on phones. */
export interface Readout {
	title: string;
	detail: string;
}

/** "0.35 % at 1,800 km" and "Waxed, Oct 3, on Grinder". */
export function readStop(kind: MeasurementKind, stop: CurveStop): Readout {
	// The values come first; the latest of them counts.
	const main = Math.max(stop.values.length - 1, 0);
	const value = stop.values.at(-1);
	const line = stop.lines[main];
	const what = value === undefined ? (line?.text ?? '') : formatMeasurement(kind, value);
	const happened = line !== undefined && line.at !== null;
	const others = stop.lines.filter((_, i) => i !== main).map(({ text }) => text);
	return {
		title: happened ? `${what} at ${stop.title}` : what,
		detail: [
			...(happened ? [] : [stop.title]),
			...others,
			...(happened && line.at !== null ? [formatShortDate(line.at)] : []),
			...(stop.bike === '' ? [] : [`on ${stop.bike}`])
		].join(', ')
	};
}

/** What stands there while nothing is read: when it is worn, else the latest value. */
export function restingReadout(curve: WearCurve, stops: CurveStop[]): Readout {
	const last = stops.findLast((stop) => stop.values.length > 0);
	const latest = last === undefined ? { title: '', detail: '' } : readStop(curve.kind, last);
	return curve.note === ''
		? { title: latest.title, detail: curve.away || latest.detail }
		: { title: curve.note, detail: curve.away || latest.title };
}
