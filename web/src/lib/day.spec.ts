import { describe, expect, it } from 'vitest';
import { dayProblem, startOfDay, toDayInput } from './day';

describe('days', () => {
	const now = new Date(2026, 11, 25, 20, 11);

	it('starts a day at midnight where the rider is', () => {
		expect(toDayInput(now)).toBe('2026-12-25');
		expect(startOfDay('2026-12-25')).toEqual(new Date(2026, 11, 25));
	});

	it('refuses days to come and unfinished years', () => {
		expect(dayProblem('2026-12-25', now)).toBeNull();
		expect(dayProblem('2024-02-29', now)).toBeNull();
		expect(dayProblem('2026-12-26', now)).toBe('That day is still to come.');
		expect(dayProblem('0024-03-01', now)).toBe('Enter the day with its full year.');
		expect(dayProblem('', now)).toBe('Enter the day with its full year.');
	});
});
