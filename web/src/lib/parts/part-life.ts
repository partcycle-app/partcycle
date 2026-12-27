import type { components } from '#lib/api/schema.js';
import {
	formatDistance,
	formatHours,
	formatMonthYear,
	formatShortDate,
	type UnitSystem
} from '#lib/shared/format.js';
import { pastTense } from '#lib/service/texts.js';
import type { HistoryEntry } from './history.js';

type UsageHistory = components['schemas']['UsageHistory'];

/** What the figures and facts need of a part view. */
interface PartWithServices {
	part: components['schemas']['ComponentDetail'];
	/** Newest first. */
	services: components['schemas']['Service'][];
}

/** A time on a bike without a break; `null` where it has no start or no end yet. */
export interface TimeOnBike {
	bike: string;
	from: Date | null;
	until: Date | null;
}

/** How far a part had been ridden at each event, and where it was. */
export interface PartLife {
	/** Metres, by the time of the event. */
	ridden: Map<number, number>;
	/** Oldest first. */
	bikes: TimeOnBike[];
}

export function partLife(history: UsageHistory, nameOf: (id: string) => string): PartLife {
	const date = (at: string | null | undefined): Date | null =>
		at === null || at === undefined ? null : new Date(at);
	return {
		ridden: new Map(history.points.map((p) => [Date.parse(p.at), p.usage.distance])),
		bikes: history.bikes.map((t) => ({
			bike: nameOf(t.bike_id),
			from: date(t.from),
			until: date(t.until)
		}))
	};
}

/** Metres ridden at an event of the part, `null` if it is not known. */
export function riddenAt(life: PartLife, at: Date): number | null {
	return life.ridden.get(at.getTime()) ?? null;
}

/** The bike the part was on; what it came off, for an unmount. `null` in stock. */
function bikeAt(life: PartLife, at: Date, leaving: boolean): string | null {
	const t = at.getTime();
	const found = life.bikes.find(({ from, until }) => {
		const start = from?.getTime() ?? -Infinity;
		const end = until?.getTime() ?? Infinity;
		return leaving ? start < t && t <= end : start <= t && t < end;
	});
	return found?.bike ?? null;
}

export type HistoryFilter = 'all' | HistoryEntry['kind'];

export interface HistoryRow extends HistoryEntry {
	/** "Grinder" or "In stock" */
	where: string;
	/** Metres ridden by then. */
	ridden: number | null;
}

export function historyRows(entries: HistoryEntry[], life: PartLife): HistoryRow[] {
	return entries.map((entry) => ({
		...entry,
		where: bikeAt(life, entry.at, entry.id.startsWith('unmount-')) ?? 'In stock',
		ridden: riddenAt(life, entry.at)
	}));
}

export interface Fact {
	label: string;
	value: string;
}

/** The four figures next to the drawing. */
export function partFigures(
	view: PartWithServices,
	life: PartLife,
	units: UnitSystem,
	now: Date
): Fact[] {
	const { part, services } = view;
	const last = services[0];
	return [
		{ label: 'Ridden', value: formatDistance(part.usage.distance, units) },
		{ label: 'Moving', value: formatHours(part.usage.moving_time) },
		place(view, life, units, now),
		{
			label: 'Last service',
			value:
				last === undefined
					? 'None yet'
					: `${formatShortDate(new Date(last.performed_at), now)}, ${pastTense[last.kind].toLowerCase()}`
		}
	];
}

function place(
	{ part }: Pick<PartWithServices, 'part'>,
	life: PartLife,
	units: UnitSystem,
	now: Date
): Fact {
	const retired = part.retired_at ?? null;
	if (retired !== null) {
		return { label: 'Retired', value: formatShortDate(new Date(retired), now) };
	}
	const last = life.bikes.at(-1);
	if (last === undefined) {
		return { label: 'In stock', value: 'Not on a bike yet' };
	}
	if (last.until !== null) {
		return { label: 'In stock since', value: formatShortDate(last.until, now) };
	}
	if (last.from === null) {
		return { label: 'On', value: last.bike };
	}
	const before = riddenAt(life, last.from);
	// The day only this year: there is little room next to the distance.
	const since =
		last.from.getFullYear() === now.getFullYear()
			? formatShortDate(last.from, now)
			: formatMonthYear(last.from);
	return {
		label: `On ${last.bike} since`,
		value:
			before === null ? since : `${since}, ${formatDistance(part.usage.distance - before, units)}`
	};
}

/** What is known about the part itself; only what was entered. */
export function partFacts({ part }: Pick<PartWithServices, 'part'>, units: UnitSystem): Fact[] {
	const make = [part.brand, part.model].filter(Boolean).join(' ');
	return [
		{ label: 'Brand and model', value: make },
		{
			label: 'Bought',
			value: part.purchased_at ? formatMonthYear(new Date(part.purchased_at)) : ''
		},
		{ label: 'Ridden before', value: formatDistance(part.initial_distance, units) },
		{ label: 'Notes', value: part.notes?.trim() ?? '' }
	].filter((fact) => fact.value !== '');
}
