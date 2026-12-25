import type { components } from './api/schema';

export type UnitSystem = components['schemas']['UnitSystem'];

const metresPerMile = 1609.344;

const whole = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });

/** Distance in the user's unit, e.g. "12,480 km" or "7,755 mi". The API is always metres. */
export function formatDistance(metres: number, units: UnitSystem): string {
	const [value, unit] =
		units === 'imperial' ? [metres / metresPerMile, 'mi'] : [metres / 1000, 'km'];
	return `${whole.format(Math.round(value))} ${unit}`;
}

/** Size of a file, e.g. "1 GB" or "1.5 GB", rounded down so that it is safe as a limit. */
export function formatBytes(bytes: number): string {
	const [size, unit] = bytes >= 1024 ** 3 ? [bytes / 1024 ** 3, 'GB'] : [bytes / 1024 ** 2, 'MB'];
	return `${String(Math.floor(size * 10) / 10)} ${unit}`;
}

const tenths = new Intl.NumberFormat('en-US', {
	minimumFractionDigits: 1,
	maximumFractionDigits: 1
});

/** Distance of one ride, e.g. "64.2 km": two recordings often differ only in the decimals. */
export function formatRideDistance(metres: number, units: UnitSystem): string {
	return units === 'imperial'
		? `${tenths.format(metres / metresPerMile)} mi`
		: `${tenths.format(metres / 1000)} km`;
}

/** Moving time in whole hours, e.g. "12 h". */
export function formatHours(seconds: number): string {
	return `${whole.format(Math.round(seconds / 3600))} h`;
}

/** Whole days between two instants, rounded towards zero. */
export function daysBetween(from: Date, to: Date): number {
	return Math.trunc((to.getTime() - from.getTime()) / 86_400_000);
}

/** Moving time as hours and minutes, e.g. "2 h 05 min" or "45 min". */
export function formatDuration(seconds: number): string {
	const minutes = Math.round(seconds / 60);
	const hours = Math.floor(minutes / 60);
	const rest = minutes % 60;
	return hours === 0
		? `${String(rest)} min`
		: `${String(hours)} h ${String(rest).padStart(2, '0')} min`;
}

const shortDate = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' });
const shortDateYear = new Intl.DateTimeFormat('en-US', {
	month: 'short',
	day: 'numeric',
	year: 'numeric'
});
const monthYear = new Intl.DateTimeFormat('en-US', { month: 'short', year: 'numeric' });

/** "Dec 10" this year, "Dec 10, 2025" before, in the device's time zone. */
export function formatShortDate(date: Date, now: Date = new Date()): string {
	return date.getFullYear() === now.getFullYear()
		? shortDate.format(date)
		: shortDateYear.format(date);
}

/** "Mar 2026", e.g. for a purchase date. */
export function formatMonthYear(date: Date): string {
	return monthYear.format(date);
}

const longMonthYear = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });

/** "December 2026", e.g. for a heading over a month of log entries. */
export function formatLongMonthYear(date: Date): string {
	return longMonthYear.format(date);
}
