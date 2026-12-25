import type { components } from './api/schema';
import { formatDistance, formatShortDate, type UnitSystem } from './format';

type Activity = components['schemas']['Activity'];
type Source = components['schemas']['Source'];

const sourceLabels: Record<Source, string> = {
	manual: 'Entered by hand',
	fit: 'FIT upload',
	gpx: 'GPX upload',
	tcx: 'TCX upload',
	strava: 'Strava export',
	intervals: 'Intervals.icu'
};

/** Origins as Intervals.icu names them; its terms ask to show them. */
const origins: Record<string, string> = {
	GARMIN_CONNECT: 'Garmin Connect',
	WAHOO: 'Wahoo',
	COROS: 'COROS',
	SUUNTO: 'Suunto',
	POLAR: 'Polar',
	ZWIFT: 'Zwift',
	STRAVA: 'Strava',
	UPLOAD: 'upload'
};

/** "FIT upload", "Intervals.icu", "Intervals.icu, from Garmin Connect" */
export function sourceLabel(source: Source, origin?: string | null): string {
	const label = sourceLabels[source];
	if (origin === null || origin === undefined || origin === '') {
		return label;
	}
	return `${label}, from ${origins[origin] ?? origin}`;
}

/**
 * The rides to list, newest first: the first page as the server has it now,
 * then the older ones that were loaded before. The first page is right about
 * all it covers, so a ride that slid up into it is not there twice, and one
 * that slid out of it (`loaded` holds the first page of back then) stays.
 */
export function withOlder(first: Activity[], loaded: Activity[]): Activity[] {
	const last = first.at(-1);
	if (last === undefined) {
		return [];
	}
	return [...first, ...loaded.filter((ride) => isOlder(ride, last))];
}

/** In the order of the API: by start, then by id. */
function isOlder(ride: Activity, than: Activity): boolean {
	const [a, b] = [Date.parse(ride.started_at), Date.parse(than.started_at)];
	return a === b ? ride.id < than.id : a < b;
}

const monthYear = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });
const month = new Intl.DateTimeFormat('en-US', { month: 'long' });

export interface RidePeriod {
	/** "week", "last-week", or a month like "2026-12". */
	key: string;
	/** "This week", "Last week", "Earlier in December", "November", "December 2025" */
	label: string;
	rides: Activity[];
}

/** Rides (newest first): this week, last week, then months, in the device's time zone. */
export function byPeriod(rides: Activity[], now: Date = new Date()): RidePeriod[] {
	// Weeks start on Monday.
	const monday = (weeksAgo: number): Date =>
		new Date(
			now.getFullYear(),
			now.getMonth(),
			now.getDate() - ((now.getDay() + 6) % 7) - 7 * weeksAgo
		);
	const [thisWeek, lastWeek] = [monday(0), monday(1)];

	const periodOf = (at: Date, newer: boolean): Omit<RidePeriod, 'rides'> => {
		if (at >= thisWeek) {
			return { key: 'week', label: 'This week' };
		}
		if (at >= lastWeek) {
			return { key: 'last-week', label: 'Last week' };
		}
		const key = `${String(at.getFullYear())}-${String(at.getMonth() + 1).padStart(2, '0')}`;
		if (at.getFullYear() !== now.getFullYear()) {
			return { key, label: monthYear.format(at) };
		}
		const name = month.format(at);
		return { key, label: newer && at.getMonth() === now.getMonth() ? `Earlier in ${name}` : name };
	};

	const periods: RidePeriod[] = [];
	for (const ride of rides) {
		const period = periodOf(new Date(ride.started_at), periods.length > 0);
		let current = periods.at(-1);
		if (current?.key !== period.key) {
			current = { ...period, rides: [] };
			periods.push(current);
		}
		current.rides.push(ride);
	}
	return periods;
}

const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });

/** "07:58–10:41": start to end, pauses included. */
export function timeRange(startedAt: string, elapsed: number): string {
	const start = new Date(startedAt);
	const end = new Date(start.getTime() + elapsed * 1000);
	return `${clock.format(start)}–${clock.format(end)}`;
}

const dayLong = new Intl.DateTimeFormat('en-US', {
	weekday: 'short',
	month: 'short',
	day: 'numeric'
});
const dayLongYear = new Intl.DateTimeFormat('en-US', {
	weekday: 'short',
	month: 'short',
	day: 'numeric',
	year: 'numeric'
});

/** "Sun, Dec 14", with the year for past years */
export function rideDay(ride: Pick<Activity, 'started_at'>, now = new Date()): string {
	const start = new Date(ride.started_at);
	return (start.getFullYear() === now.getFullYear() ? dayLong : dayLongYear).format(start);
}

/** "Sun, Dec 14, 07:12–10:48" */
export function rideWhen(
	ride: Pick<Activity, 'started_at' | 'elapsed_time'>,
	now = new Date()
): string {
	return `${rideDay(ride, now)}, ${timeRange(ride.started_at, ride.elapsed_time)}`;
}

/** "1,240 m" */
export function formatElevation(
	metres: number,
	units: components['schemas']['UnitSystem']
): string {
	const value = units === 'imperial' ? metres * 3.28084 : metres;
	return `${Math.round(value).toLocaleString('en-US')} ${units === 'imperial' ? 'ft' : 'm'}`;
}

/** The first moment of last month: where the rides for `rideFigures` start. */
export function startOfLastMonth(now: Date): Date {
	return new Date(now.getFullYear(), now.getMonth() - 1, 1);
}

/** "6 rides, 245 km" */
function sum(rides: Activity[], units: UnitSystem): string {
	if (rides.length === 0) {
		return 'No rides';
	}
	const distance = rides.reduce((total, ride) => total + ride.distance, 0);
	return `${String(rides.length)} ${rides.length === 1 ? 'ride' : 'rides'}, ${formatDistance(distance, units)}`;
}

/** Figures above the rides of a bike. `recent` holds all rides since `startOfLastMonth`. */
export function rideFigures(
	last: Activity | undefined,
	recent: Activity[],
	units: UnitSystem,
	now: Date
): { label: string; value: string }[] {
	const thisMonth = new Date(now.getFullYear(), now.getMonth(), 1);
	const isNew = (ride: Activity): boolean => new Date(ride.started_at) >= thisMonth;
	return [
		{
			label: 'Last ride',
			value:
				last === undefined
					? 'None yet'
					: `${formatShortDate(new Date(last.started_at), now)}, ${formatDistance(last.distance, units)}`
		},
		{ label: 'This month', value: sum(recent.filter(isNew), units) },
		{
			label: 'Last month',
			value: sum(
				recent.filter((ride) => !isNew(ride)),
				units
			)
		}
	];
}
