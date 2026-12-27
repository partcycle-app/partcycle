import type { components } from '#lib/api/schema.js';
import { typeLabel } from './labels.js';
import { formatShortDate } from '#lib/shared/format.js';
import { logEntry, type BikeLogEntry } from './history.js';
import type { ProductNames } from '#lib/service/products.js';

type LogEntry = components['schemas']['LogEntry'];

export type LogFilter = 'all' | 'service' | 'measurement' | 'parts';

/** An entry of a bike's log as the table and the pane of a wide screen show it. */
export interface LogLine extends BikeLogEntry {
	kind: Exclude<LogFilter, 'all'>;
	/** The service, measurement or mount it stands for. */
	recordId: string;
	/** The same event in the history of its part. */
	historyId: string;
	/** "Chain"; "Bike" for the bike itself. */
	type: string;
	note: string | null;
}

const kinds = {
	service: 'service',
	measurement: 'measurement',
	mounted: 'parts',
	unmounted: 'parts',
	replaced: 'parts'
} as const;

const historyKinds = {
	service: 'service',
	measurement: 'measurement',
	mounted: 'mount',
	unmounted: 'unmount',
	replaced: 'mount'
} as const;

function noteOf(entry: LogEntry): string | null {
	const note =
		entry.kind === 'service'
			? entry.service.notes
			: entry.kind === 'measurement'
				? entry.measurement.notes
				: null;
	return note?.trim() ? note : null;
}

export function logLine(
	entry: LogEntry,
	bikeId: string,
	products: ProductNames,
	now: Date
): LogLine {
	const line = logEntry(entry, bikeId, products, now);
	return {
		...line,
		kind: kinds[entry.kind],
		recordId: entry.id,
		historyId: `${historyKinds[entry.kind]}-${entry.id}`,
		type: line.part.isBike ? 'Bike' : typeLabel(line.part.type),
		note: noteOf(entry)
	};
}

/** Lines of one kind with every word of `query` in what the table shows, or in the note. */
export function searchLog(lines: LogLine[], filter: LogFilter, query: string): LogLine[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);
	return lines.filter((line) => {
		if (filter !== 'all' && line.kind !== filter) {
			return false;
		}
		const text = [
			line.text,
			line.service?.product,
			line.part.name,
			line.type,
			line.elsewhere,
			line.note
		]
			.join(' ')
			.toLowerCase();
		return words.every((word) => text.includes(word));
	});
}

/** The four figures above the log. `complete`: no older entries are left to load. */
export function logFigures(
	lines: LogLine[],
	complete: boolean,
	now: Date
): { label: string; value: string }[] {
	const oldest = lines.at(-1);
	const latest = (kind: LogLine['kind']): string => {
		const line = lines.find((l) => l.kind === kind);
		if (line !== undefined) {
			return `${line.date}, ${line.part.name}`;
		}
		return complete || oldest === undefined ? 'None yet' : `Before ${oldest.date}`;
	};
	const year = now.getFullYear();
	const services = lines.filter((l) => l.kind === 'service' && l.at.getFullYear() === year).length;
	const all = complete || (oldest !== undefined && oldest.at.getFullYear() < year);
	return [
		{ label: 'Last service', value: latest('service') },
		{ label: 'Last measured', value: latest('measurement') },
		{ label: 'Last part change', value: latest('parts') },
		{
			label: `In ${String(year)}`,
			value: `${String(services)}${all ? '' : '+'} ${services === 1 && all ? 'service' : 'services'}`
		}
	];
}

const weekday = new Intl.DateTimeFormat('en-US', { weekday: 'short' });
const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });

/** "Fri, Nov 20, 18:20" */
export function logWhen(at: Date, now: Date): string {
	return `${weekday.format(at)}, ${formatShortDate(at, now)}, ${clock.format(at)}`;
}
