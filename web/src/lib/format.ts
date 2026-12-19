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

/** Moving time in whole hours, e.g. "12 h". */
export function formatHours(seconds: number): string {
	return `${whole.format(Math.round(seconds / 3600))} h`;
}

/** Whole days between two instants, rounded towards zero. */
export function daysBetween(from: Date, to: Date): number {
	return Math.trunc((to.getTime() - from.getTime()) / 86_400_000);
}
