import type { components } from '#lib/api/schema.js';
import type { ProductNames } from '#lib/service/products.js';
import type { Happening } from '#lib/service/service.js';
import {
	formatMeasurement,
	type LoggedService,
	loggedService,
	measurementLabels
} from '#lib/service/texts.js';
import { formatLongMonthYear, formatShortDate } from '#lib/shared/format.js';

type ComponentType = components['schemas']['ComponentType'];
type Measurement = components['schemas']['Measurement'];
type Mount = components['schemas']['Mount'];
type Service = components['schemas']['Service'];
type LogEntry = components['schemas']['LogEntry'];

export interface HistoryEntry {
	id: string;
	at: Date;
	/** "Dec 10" */
	date: string;
	text: string;
	/** What was measured, for a line of its own: "Elongation 0.25 %"; `null` for anything else. */
	measured: string | null;
	/** What its icon stands for. */
	icon: Happening;
	kind: 'service' | 'measurement' | 'mount';
	/** The service, measurement or mount it stands for. */
	recordId: string;
	/** Empty without one. */
	note: string;
	/** The service it stands for; `null` for anything else. */
	service: LoggedService | null;
}

/**
 * The part's history, newest first: services, measurements and mounts. What
 * was measured at a service is an entry of its own, too. `nameOf` names a parent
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
			measured: null,
			icon: service.kind,
			kind: 'service',
			recordId: service.id,
			note: service.note.trim(),
			service
		});
	}
	for (const m of measurements) {
		const value = formatMeasurement(m.kind, m.value);
		entries.push({
			id: `measurement-${m.id}`,
			at: new Date(m.measured_at),
			text: `Measured ${measurementLabels[m.kind].toLowerCase()} ${value}`,
			measured: `${measurementLabels[m.kind]} ${value}`,
			icon: 'measure',
			kind: 'measurement',
			recordId: m.id,
			note: m.notes?.trim() ?? '',
			service: null
		});
	}
	const stayedOn = new Set(mounts.filter((m) => m.on_bike_since !== null).map((m) => m.mounted_at));
	for (const mount of mounts) {
		const parent = nameOf(mount.parent_id);
		if (!stayedOn.has(mount.mounted_at)) {
			entries.push({
				id: `mount-${mount.id}`,
				at: new Date(mount.mounted_at),
				text: `Mounted on ${parent}`,
				measured: null,
				icon: 'mounted',
				kind: 'mount',
				recordId: mount.id,
				note: '',
				service: null
			});
		}
		if (mount.unmounted_at !== null && !stayedOn.has(mount.unmounted_at)) {
			entries.push({
				id: `unmount-${mount.id}`,
				at: new Date(mount.unmounted_at),
				text: `Unmounted from ${parent}`,
				measured: null,
				icon: 'unmounted',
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

export interface BikeLogEntry {
	id: string;
	at: Date;
	date: string;
	/** "Waxed", "Mounted on DT 1800" */
	text: string;
	/** What was measured, for a line of its own: "Elongation 0.25 %"; `null` for anything else. */
	measured: string | null;
	/** What its icon stands for. */
	icon: Happening;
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
	const where = entry.bike;
	const base = {
		id: `${entry.kind}-${entry.id}`,
		at,
		date: formatShortDate(at, now),
		elsewhere: where === null ? 'in stock' : where.id === bikeId ? null : `on ${where.name}`,
		measured: null,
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
			return { ...base, part, text: service.text, icon: service.kind, service };
		}
		case 'measurement': {
			const { kind, value } = entry.measurement;
			return {
				...base,
				part,
				icon: 'measure',
				text: `Measured ${measurementLabels[kind].toLowerCase()} ${formatMeasurement(kind, value)}`,
				measured: `${measurementLabels[kind]} ${formatMeasurement(kind, value)}`
			};
		}
		case 'mounted':
			return { ...base, part, text: `Mounted on ${entry.parent.name}`, icon: 'mounted' };
		case 'unmounted':
			return { ...base, part, text: `Unmounted from ${entry.parent.name}`, icon: 'unmounted' };
		case 'replaced':
			return {
				...base,
				part,
				text: `Replaced ${entry.replaced.name} on ${entry.parent.name}`,
				icon: 'replace'
			};
	}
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
