import { toLocalInput } from './service.js';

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
