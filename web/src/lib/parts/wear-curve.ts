import type { components } from '#lib/api/schema.js';
import { formatDistance, metresPer, type UnitSystem } from '#lib/shared/format.js';
import { ruleAction, statusOf, type Status } from '#lib/service/status.js';
import { riddenAt, type PartLife } from './part-life.js';
import type { PartView } from './part-page.js';
import { formatMeasurement, measurementLabels, pastTense } from '#lib/service/texts.js';

type ComponentType = components['schemas']['ComponentType'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type ServiceKind = components['schemas']['ServiceKind'];

/** Metres ridden and what was measured (or a new part has) then. */
export interface CurvePoint {
	distance: number;
	value: number;
}

export interface MeasuredPoint extends CurvePoint {
	at: Date;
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
	/** "Worn at about 2,200 km, 960 km from now"; empty when nothing can be said. */
	note: string;
	/** The value a new part starts with, where that is fixed. */
	start: CurvePoint | null;
	/** By distance. */
	measured: MeasuredPoint[];
	limit: number | null;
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

/** Where a straight line from the first to the latest value meets the limit. */
function forecastOf(line: CurvePoint[], limit: number | null): number | null {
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

/** Where the limit is probably reached, rounded for people. */
function guessedLimit(forecast: number, units: UnitSystem): number {
	return roundTo(forecast < 1000 * metresPer[units] ? 10 : 100, forecast, units);
}

function noteOf(
	curve: Pick<WearCurve, 'measured' | 'limit' | 'now' | 'forecast'>,
	worn: boolean,
	units: UnitSystem
): string {
	if (worn) {
		return 'Worn out';
	}
	if (curve.forecast === null) {
		// A single value of a part whose new value is unknown.
		return curve.measured.length === 1 && curve.limit !== null
			? 'Measure again later to see when it is worn'
			: '';
	}
	const guess = guessedLimit(curve.forecast, units);
	const left = roundTo(10, guess - curve.now, units);
	return left <= 0
		? 'Probably worn by now'
		: `Worn at about ${formatDistance(guess, units)}, ${formatDistance(left, units)} from now`;
}

/**
 * Wear over the distance ridden, for parts that are measured. Without a
 * measurement it is an example of what will be there; `null` for parts where
 * there is nothing to measure.
 */
export function wearCurve(view: PartView, life: PartLife, units: UnitSystem): WearCurve | null {
	const { part } = view;
	const usual = measuredOn[part.type];
	const wear =
		part.wear.find((w) => w.kind === usual) ?? part.wear.find((w) => (w.latest ?? null) !== null);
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
		const can = part.serviceable && (part.retired_at ?? null) === null;
		return can ? exampleCurve(kind) : null;
	}

	const fresh = wear?.new_value ?? null;
	const start =
		fresh === null || measured[0]?.distance === 0 ? null : { distance: 0, value: fresh };
	const limit = wear?.limit ?? null;
	const now = part.usage.distance;
	const worn = wear?.worn ?? false;
	const retired = (part.retired_at ?? null) !== null;
	const line = start === null ? measured : [start, ...measured];
	const forecast = worn || retired ? null : forecastOf(line, limit);
	return {
		kind,
		label: measurementLabels[kind],
		note: retired ? '' : noteOf({ measured, limit, now, forecast }, worn, units),
		start,
		measured,
		limit,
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
		const left = rule.status.remaining_distance ?? null;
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
		start,
		measured,
		limit,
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
	const line = [...(curve.start === null ? [] : [curve.start]), ...curve.measured];
	const reached = Math.max(curve.now, ...line.map((p) => p.distance), 1000);
	// A limit far away would squeeze what was measured into a corner.
	const distance = 1.08 * Math.max(reached * 1.05, Math.min(curve.forecast ?? 0, reached * 3));
	const values = [...line.map((p) => p.value), ...(curve.limit === null ? [] : [curve.limit])];
	const low = Math.min(...values);
	const high = Math.max(...values);
	const room = (high - low || Math.abs(high) || 1) * 0.12;
	return { distance, low: low === 0 ? 0 : Math.max(low - room, 0), high: high + room };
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
			lines: [{ text: `Limit of ${formatMeasurement(kind, limit)} reached`, at: null }]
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
