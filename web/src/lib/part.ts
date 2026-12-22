import type { components } from './api/schema';
import { ruleAction } from './bike';
import {
	formatDistance,
	formatHours,
	formatLongMonthYear,
	formatShortDate,
	type UnitSystem
} from './format';

type Measurement = components['schemas']['Measurement'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type Mount = components['schemas']['Mount'];
type Service = components['schemas']['Service'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

function plural(n: number, one: string, many: string): string {
	return `${String(n)} ${n === 1 ? one : many}`;
}

/** "6 months", "2 weeks", "10 days": the largest unit that divides evenly. */
export function formatDays(days: number): string {
	if (days % 365 === 0) {
		return plural(days / 365, 'year', 'years');
	}
	if (days % 30 === 0) {
		return plural(days / 30, 'month', 'months');
	}
	if (days % 7 === 0) {
		return plural(days / 7, 'week', 'weeks');
	}
	return plural(days, 'day', 'days');
}

/** "Wax every 500 km", "Top up sealant every 400 km or 3 months". */
export function ruleTitle(rule: ServiceRule, units: UnitSystem): string {
	const every: string[] = [];
	if (rule.interval_distance !== null && rule.interval_distance !== undefined) {
		every.push(formatDistance(rule.interval_distance, units));
	}
	if (rule.interval_moving_time !== null && rule.interval_moving_time !== undefined) {
		every.push(formatHours(rule.interval_moving_time));
	}
	if (rule.interval_days !== null && rule.interval_days !== undefined) {
		every.push(formatDays(rule.interval_days));
	}
	const action = ruleAction(rule.kind);
	return every.length === 0 ? action : `${action} every ${every.join(' or ')}`;
}

const shortActions: Partial<Record<ServiceKind, string>> = {
	sealant_refresh: 'Top up',
	brake_bleed: 'Bleed'
};

/**
 * The labelled action on a rule card: "Wax", "Top up", or "Measure" where a
 * measurement decides (chain, rotor).
 */
export function ruleButton(rule: ServiceRule): { label: string; measure: boolean } {
	if (
		rule.deferral === 'measure_instead' &&
		rule.measured_by !== null &&
		rule.measured_by !== undefined
	) {
		return { label: 'Measure', measure: true };
	}
	return { label: shortActions[rule.kind] ?? ruleAction(rule.kind), measure: false };
}

export const measurementLabels: Record<MeasurementKind, string> = {
	chain_elongation: 'Elongation',
	tread_depth: 'Tread depth',
	pad_thickness: 'Pad thickness',
	rotor_thickness: 'Rotor thickness'
};

const units: Record<MeasurementKind, string> = {
	chain_elongation: '%',
	tread_depth: 'mm',
	pad_thickness: 'mm',
	rotor_thickness: 'mm'
};

const twoDecimals = new Intl.NumberFormat('en-US', {
	minimumFractionDigits: 2,
	maximumFractionDigits: 2
});
const oneDecimal = new Intl.NumberFormat('en-US', { maximumFractionDigits: 1 });

/** "0.25 %", "1.5 mm". */
export function formatMeasurement(kind: MeasurementKind, value: number): string {
	const unit = units[kind];
	return `${unit === '%' ? twoDecimals.format(value) : oneDecimal.format(value)} ${unit}`;
}

const pastTense: Record<ServiceKind, string> = {
	wax: 'Waxed',
	lube: 'Lubed',
	clean: 'Cleaned',
	sealant_refresh: 'Topped up sealant',
	brake_bleed: 'Bled brakes',
	replace: 'Replaced',
	truing: 'Trued',
	pad_check: 'Checked pads',
	check: 'Checked',
	hub_service: 'Serviced hub',
	freehub_service: 'Serviced freehub',
	overhaul: 'Overhauled',
	lower_leg_service: 'Serviced lower legs',
	air_can_service: 'Serviced air can',
	damper_service: 'Full service done'
};

/** "Waxed", "Topped up sealant". */
export function serviceText(
	kind: ServiceKind,
	measurements: Pick<Measurement, 'kind' | 'value'>[]
): string {
	const done = pastTense[kind];
	if (measurements.length === 0) {
		return done;
	}
	const measured = measurements.map((m) => formatMeasurement(m.kind, m.value)).join(', ');
	return `${done}, measured ${measured}`;
}

export interface HistoryEntry {
	id: string;
	at: Date;
	/** "Dec 10" */
	date: string;
	text: string;
}

/**
 * The part's history, newest first: services (with what was measured),
 * measurements taken on their own, and mounts. `nameOf` names a parent
 * (bike or part) by id.
 */
export function buildHistory(
	services: Service[],
	measurements: Measurement[],
	mounts: Mount[],
	nameOf: (id: string) => string,
	now: Date
): HistoryEntry[] {
	const entries: Omit<HistoryEntry, 'date'>[] = [];
	for (const service of services) {
		entries.push({
			id: `service-${service.id}`,
			at: new Date(service.performed_at),
			text: serviceText(service.kind, service.measurements)
		});
	}
	for (const m of measurements) {
		if (m.service_id !== null && m.service_id !== undefined) {
			continue;
		}
		entries.push({
			id: `measurement-${m.id}`,
			at: new Date(m.measured_at),
			text: `Measured ${measurementLabels[m.kind].toLowerCase()} ${formatMeasurement(m.kind, m.value)}`
		});
	}
	for (const mount of mounts) {
		const parent = nameOf(mount.parent_id);
		entries.push({
			id: `mount-${mount.id}`,
			at: new Date(mount.mounted_at),
			text: `Mounted on ${parent}`
		});
		if (mount.unmounted_at !== null && mount.unmounted_at !== undefined) {
			entries.push({
				id: `unmount-${mount.id}`,
				at: new Date(mount.unmounted_at),
				text: `Unmounted from ${parent}`
			});
		}
	}
	entries.sort((a, b) => b.at.getTime() - a.at.getTime());
	return entries.map((e) => ({ ...e, date: formatShortDate(e.at, now) }));
}

type LogEntry = components['schemas']['LogEntry'];

export interface BikeLogEntry {
	id: string;
	at: Date;
	date: string;
	/** "Waxed, measured 0.25 %", "Mounted on DT 1800" */
	text: string;
	/** The part it happened to; links to its page unless it is the bike. */
	part: { id: string; name: string; isBike: boolean };
	/**
	 * Where the part was when it happened another bike than the one shown,
	 * "on Commuter" or "in stock"; `null` on this bike.
	 */
	elsewhere: string | null;
}

/**
 * One line of the log of bike `bikeId`. A part's history moves with it, so
 * entries from its time on other bikes or in stock say where it was.
 */
export function logEntry(entry: LogEntry, bikeId: string, now: Date): BikeLogEntry {
	const at = new Date(entry.at);
	const where = entry.bike ?? null;
	const base = {
		id: `${entry.kind}-${entry.id}`,
		at,
		date: formatShortDate(at, now),
		elsewhere: where === null ? 'in stock' : where.id === bikeId ? null : `on ${where.name}`
	};
	const part = {
		id: entry.component.id,
		name: entry.component.name,
		isBike: entry.component.type === 'bike'
	};
	switch (entry.kind) {
		case 'service':
			return { ...base, part, text: serviceText(entry.service.kind, entry.service.measurements) };
		case 'measurement': {
			const { kind, value } = entry.measurement;
			return {
				...base,
				part,
				text: `Measured ${measurementLabels[kind].toLowerCase()} ${formatMeasurement(kind, value)}`
			};
		}
		case 'mounted':
			return { ...base, part, text: `Mounted on ${entry.parent.name}` };
		case 'unmounted':
			return { ...base, part, text: `Unmounted from ${entry.parent.name}` };
		case 'replaced':
			return { ...base, part, text: `Replaced ${entry.replaced.name} on ${entry.parent.name}` };
	}
}

type Wear = components['schemas']['Wear'];

export interface WearGauge {
	label: string;
	/** "0.25 % / 0.50 %", or the limit alone before the first measurement. */
	value: string;
	/** "Measured Dec 10 · warn at 0.40 %" */
	note: string;
	/** Share of the way from new (or first measured) to the limit, 0 to 1. */
	used: number;
	/** Where "Soon" starts on the bar, as a share. */
	warnAt: number;
	status: 'ok' | 'soon' | 'due';
}

/** Share of the wear range from which the bar shows "Soon", like service rules. */
const warnShare = 0.8;

/**
 * The wear bar for one measurement kind: from a new part (or the first
 * measurement where new parts differ, e.g. pad thickness) to the limit.
 * `null` without a limit or a starting point; the latest value is then
 * shown on its own.
 */
export function wearGauge(wear: Wear, now: Date): WearGauge | null {
	const start = wear.new_value ?? wear.first?.value;
	const { limit } = wear;
	if (start === undefined || limit === null || limit === undefined || limit === start) {
		return null;
	}
	const label = measurementLabels[wear.kind];
	const warn = start + (limit - start) * warnShare;
	const latest = wear.latest;
	if (latest === null || latest === undefined) {
		return {
			label,
			value: `limit ${formatMeasurement(wear.kind, limit)}`,
			note: 'Not measured yet',
			used: 0,
			warnAt: warnShare,
			status: 'ok'
		};
	}
	const used = (latest.value - start) / (limit - start);
	return {
		label,
		value: `${formatMeasurement(wear.kind, latest.value)} / ${formatMeasurement(wear.kind, limit)}`,
		note: `Measured ${formatShortDate(new Date(latest.measured_at), now)} · warn at ${formatMeasurement(wear.kind, warn)}`,
		used: Math.min(Math.max(used, 0), 1),
		warnAt: warnShare,
		status: wear.worn || used >= 1 ? 'due' : used >= warnShare ? 'soon' : 'ok'
	};
}

export interface LogMonth {
	/** "December 2026" */
	label: string;
	entries: BikeLogEntry[];
}

/** Log entries (newest first) under a heading per month, in the device's time zone. */
export function byMonth(entries: BikeLogEntry[]): LogMonth[] {
	const months: LogMonth[] = [];
	for (const entry of entries) {
		const label = formatLongMonthYear(entry.at);
		const last = months.at(-1);
		if (last?.label === label) {
			last.entries.push(entry);
		} else {
			months.push({ label, entries: [entry] });
		}
	}
	return months;
}
