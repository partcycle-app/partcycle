import { formatShortDate } from './format.js';

/** The value of a date input for the day of `date`, in the rider's time zone. */
export function toDayInput(date: Date): string {
	return toLocalInput(date).slice(0, 10);
}

/** The start of the day in a date input: rides on that day count. */
export function startOfDay(value: string): Date {
	return new Date(`${value}T00:00`);
}

/** Why the day cannot be one a part was mounted on, `null` if it can. */
export function dayProblem(value: string, now: Date): string | null {
	const day = startOfDay(value);
	if (Number.isNaN(day.getTime()) || day.getFullYear() < 1900) {
		return 'Enter the day with its full year.';
	}
	return day > now ? 'That day is still to come.' : null;
}

const clock = new Intl.DateTimeFormat('en-US', {
	hour: '2-digit',
	minute: '2-digit',
	hourCycle: 'h23'
});

/** "Dec 20, 14:30", with the year if it is another one. */
export function formatMoment(date: Date, now: Date): string {
	return `${formatShortDate(date, now)}, ${clock.format(date)}`;
}

/** Why a `datetime-local` value cannot be when something was done, `null` if it can. */
export function momentProblem(value: string, now: Date): string | null {
	const at = new Date(value);
	if (Number.isNaN(at.getTime()) || at.getFullYear() < 1900) {
		return 'Enter the date with its full year and the time.';
	}
	return at > now ? 'That time is still to come.' : null;
}

/** A `datetime-local` value for `date` in the device's time zone. */
export function toLocalInput(date: Date): string {
	const pad = (n: number): string => String(n).padStart(2, '0');
	return `${String(date.getFullYear())}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
