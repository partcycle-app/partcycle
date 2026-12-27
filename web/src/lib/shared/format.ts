import type { components } from '#lib/api/schema.js';

export type UnitSystem = components['schemas']['UnitSystem'];

/** Metres in a kilometre or a mile. */
export const metresPer: Record<UnitSystem, number> = { metric: 1000, imperial: 1609.344 };

const whole = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });

/** "1,240": a number of things, rounded to a whole one. */
export function formatCount(count: number): string {
	return whole.format(Math.round(count));
}

/** "km" or "mi" */
export function distanceUnit(units: UnitSystem): string {
	return units === 'imperial' ? 'mi' : 'km';
}

/** Distance in the user's unit, e.g. "12,480 km" or "7,755 mi". The API is always metres. */
export function formatDistance(metres: number, units: UnitSystem): string {
	return `${formatCount(metres / metresPer[units])} ${distanceUnit(units)}`;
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
	return `${tenths.format(metres / metresPer[units])} ${distanceUnit(units)}`;
}

/** Moving time in whole hours, e.g. "12 h". */
export function formatHours(seconds: number): string {
	return `${formatCount(seconds / 3600)} h`;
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

const clock = new Intl.DateTimeFormat('en-US', {
	hour: '2-digit',
	minute: '2-digit',
	hourCycle: 'h23'
});
const weekday = new Intl.DateTimeFormat('en-US', { weekday: 'short' });

/** "14:30" in the device's time zone. */
export function formatClock(date: Date): string {
	return clock.format(date);
}

/** "Sat" */
export function formatWeekday(date: Date): string {
	return weekday.format(date);
}

/** "Sat, Dec 20", with the year if it is another one. */
export function formatWeekdayDate(date: Date, now: Date = new Date()): string {
	return `${formatWeekday(date)}, ${formatShortDate(date, now)}`;
}

const longMonthYear = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });

/** "December 2026", e.g. for a heading over a month of log entries. */
export function formatLongMonthYear(date: Date): string {
	return longMonthYear.format(date);
}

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

/** Metres from what the rider typed in their unit, see `parseNumber`. */
export function parseDistance(value: string, units: UnitSystem): number | null {
	const number = parseNumber(value);
	return number === null ? null : Math.round(number * metresPer[units]);
}

/**
 * The number that the rider typed, 0 for nothing, `null` for nonsense. Commas
 * and points work both ways, as in "1,200.5" and "1.200,5": a separator
 * before exactly three digits groups thousands, any other is the decimal one.
 */
export function parseNumber(value: string): number | null {
	const trimmed = value.replace(/\s/g, '');
	if (trimmed === '') {
		return 0;
	}
	const grouped = /^([1-9]\d{0,2}(?:([.,])\d{3})(?:\2\d{3})*)(?:(?!\2)[.,](\d*))?$/.exec(trimmed);
	const plain = /^(\d*)(?:[.,](\d*))?$/.exec(trimmed);
	const [integer, decimals] =
		grouped === null ? [plain?.[1], plain?.[2]] : [grouped[1]?.replace(/[.,]/g, ''), grouped[3]];
	const number = Number.parseFloat(`${integer ?? ''}.${decimals ?? ''}`);
	return Number.isFinite(number) ? number : null;
}
