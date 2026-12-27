import { describe, expect, it } from 'vitest';
import { dayProblem, momentProblem, startOfDay, toDayInput } from './day.js';

describe('momentProblem', () => {
	const noon = new Date(2026, 11, 25, 12);

	it('takes any time up to now', () => {
		expect(momentProblem('2026-12-25T11:59', noon)).toBeNull();
		expect(momentProblem('2026-12-25T12:01', noon)).toContain('still to come');
	});

	it('refuses a date that is not whole', () => {
		expect(momentProblem('', noon)).toContain('full year');
		expect(momentProblem('0025-12-01T10:00', noon)).toContain('full year');
	});
});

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
