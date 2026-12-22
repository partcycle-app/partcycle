import type { components } from './api/schema';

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

/** "FIT upload", "Intervals.icu", "Intervals.icu · from Garmin Connect" */
export function sourceLabel(source: Source, origin?: string | null): string {
	const label = sourceLabels[source];
	if (origin === null || origin === undefined || origin === '') {
		return label;
	}
	return `${label} · from ${origins[origin] ?? origin}`;
}

const monthYear = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });
const month = new Intl.DateTimeFormat('en-US', { month: 'long' });

export interface RideMonth {
	/** "2026-12" */
	key: string;
	/** "December" this year, "December 2025" before. */
	label: string;
	rides: Activity[];
}

/** Rides (newest first) in months, in the device's time zone. */
export function byMonth(rides: Activity[], now: Date = new Date()): RideMonth[] {
	const months: RideMonth[] = [];
	for (const ride of rides) {
		const at = new Date(ride.started_at);
		const key = `${String(at.getFullYear())}-${String(at.getMonth() + 1).padStart(2, '0')}`;
		let current = months.at(-1);
		if (current?.key !== key) {
			current = {
				key,
				label: at.getFullYear() === now.getFullYear() ? month.format(at) : monthYear.format(at),
				rides: []
			};
			months.push(current);
		}
		current.rides.push(ride);
	}
	return months;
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

/** "Sun, Dec 14 · 07:12–10:48" */
export function rideWhen(
	ride: Pick<Activity, 'started_at' | 'elapsed_time'>,
	now = new Date()
): string {
	const start = new Date(ride.started_at);
	const day = start.getFullYear() === now.getFullYear() ? dayLong : dayLongYear;
	return `${day.format(start)} · ${timeRange(ride.started_at, ride.elapsed_time)}`;
}

/** "1,240 m" */
export function formatElevation(
	metres: number,
	units: components['schemas']['UnitSystem']
): string {
	const value = units === 'imperial' ? metres * 3.28084 : metres;
	return `${Math.round(value).toLocaleString('en-US')} ${units === 'imperial' ? 'ft' : 'm'}`;
}
