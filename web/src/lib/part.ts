import type { components } from './api/schema';
import { partLabel } from './bike';
import {
	formatDistance,
	formatHours,
	formatLongMonthYear,
	formatMonthYear,
	formatShortDate,
	type UnitSystem
} from './format';
import { ruleAction, type Status } from './garage';
import type { ProductNames } from './products.js';

type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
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

/** "500 km", "400 km or 3 months"; empty for a rule without intervals. */
export function ruleInterval(
	rule: Pick<ServiceRule, 'interval_distance' | 'interval_moving_time' | 'interval_days'>,
	units: UnitSystem
): string {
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
	return every.join(' or ');
}

/** "Wax every 500 km", "Top up sealant every 400 km or 3 months". */
export function ruleTitle(rule: ServiceRule, units: UnitSystem): string {
	const action = ruleAction(rule.kind);
	const interval = ruleInterval(rule, units);
	return interval === '' ? action : `${action} every ${interval}`;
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

/** What a finished service is called: "Waxed". */
export const pastTense: Record<ServiceKind, string> = {
	wax: 'Waxed',
	lube: 'Lubed',
	clean: 'Cleaned',
	sealant_refresh: 'Topped up sealant',
	brake_bleed: 'Bled',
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

/** A service as its form edits it. */
export interface LoggedService {
	id: string;
	kind: ServiceKind;
	at: Date;
	/** "Waxed, measured 0.25 %" */
	text: string;
	/** What it was done with, "Silca Secret Chain Blend"; `null` if not known. */
	product: string | null;
	/** The catalog entry of that. */
	productId: string | null;
	/** Empty without one. */
	note: string;
}

function loggedService(service: Service, products: ProductNames): LoggedService {
	return {
		id: service.id,
		kind: service.kind,
		at: new Date(service.performed_at),
		text: serviceText(service.kind, service.measurements),
		product: products.get(service.product_id ?? '') ?? null,
		productId: service.product_id ?? null,
		note: service.notes ?? ''
	};
}

export interface HistoryEntry {
	id: string;
	at: Date;
	/** "Dec 10" */
	date: string;
	text: string;
	kind: 'service' | 'measurement' | 'mount';
	/** The service, measurement or mount it stands for. */
	recordId: string;
	/** Empty without one. */
	note: string;
	/** The service it stands for; `null` for anything else. */
	service: LoggedService | null;
}

/**
 * The part's history, newest first: services (with what was measured),
 * measurements taken on their own, and mounts. `nameOf` names a parent
 * (bike or part) by id. Of a part older than the one it hangs on, only its own
 * day shows: nothing happened to it when that one came.
 */
export function buildHistory(
	services: Service[],
	measurements: Measurement[],
	mounts: Mount[],
	nameOf: (id: string) => string,
	products: ProductNames,
	now: Date
): HistoryEntry[] {
	const entries: Omit<HistoryEntry, 'date'>[] = [];
	for (const entry of services) {
		const service = loggedService(entry, products);
		entries.push({
			id: `service-${service.id}`,
			at: service.at,
			text: service.text,
			kind: 'service',
			recordId: service.id,
			note: service.note.trim(),
			service
		});
	}
	for (const m of measurements) {
		if (m.service_id !== null && m.service_id !== undefined) {
			continue;
		}
		entries.push({
			id: `measurement-${m.id}`,
			at: new Date(m.measured_at),
			text: `Measured ${measurementLabels[m.kind].toLowerCase()} ${formatMeasurement(m.kind, m.value)}`,
			kind: 'measurement',
			recordId: m.id,
			note: m.notes?.trim() ?? '',
			service: null
		});
	}
	const stayedOn = new Set(
		mounts.filter((m) => (m.on_bike_since ?? null) !== null).map((m) => m.mounted_at)
	);
	for (const mount of mounts) {
		const parent = nameOf(mount.parent_id);
		if (!stayedOn.has(mount.mounted_at)) {
			entries.push({
				id: `mount-${mount.id}`,
				at: new Date(mount.mounted_at),
				text: `Mounted on ${parent}`,
				kind: 'mount',
				recordId: mount.id,
				note: '',
				service: null
			});
		}
		if (
			mount.unmounted_at !== null &&
			mount.unmounted_at !== undefined &&
			!stayedOn.has(mount.unmounted_at)
		) {
			entries.push({
				id: `unmount-${mount.id}`,
				at: new Date(mount.unmounted_at),
				text: `Unmounted from ${parent}`,
				kind: 'mount',
				recordId: mount.id,
				note: '',
				service: null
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
	part: { id: string; name: string; type: ComponentType; isBike: boolean };
	/**
	 * Where the part was when it happened another bike than the one shown,
	 * "on Commuter" or "in stock"; `null` on this bike.
	 */
	elsewhere: string | null;
	/** The service it stands for; `null` for anything else. */
	service: LoggedService | null;
}

/**
 * One line of the log of bike `bikeId`. A part's history moves with it, so
 * entries from its time on other bikes or in stock say where it was.
 */
export function logEntry(
	entry: LogEntry,
	bikeId: string,
	products: ProductNames,
	now: Date
): BikeLogEntry {
	const at = new Date(entry.at);
	const where = entry.bike ?? null;
	const base = {
		id: `${entry.kind}-${entry.id}`,
		at,
		date: formatShortDate(at, now),
		elsewhere: where === null ? 'in stock' : where.id === bikeId ? null : `on ${where.name}`,
		service: null
	};
	const part = {
		id: entry.component.id,
		name: entry.component.name,
		type: entry.component.type,
		isBike: entry.component.type === 'bike'
	};
	switch (entry.kind) {
		case 'service': {
			const service = loggedService(entry.service, products);
			return { ...base, part, text: service.text, service };
		}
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

export interface LogMonth<T extends BikeLogEntry = BikeLogEntry> {
	/** "December 2026" */
	label: string;
	entries: T[];
}

/** Log entries (newest first) under a heading per month, in the device's time zone. */
export function byMonth<T extends BikeLogEntry>(entries: T[]): LogMonth<T>[] {
	const months: LogMonth<T>[] = [];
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
