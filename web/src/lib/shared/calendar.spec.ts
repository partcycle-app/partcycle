import { describe, expect, it } from 'vitest';
import { addDays, addMonths, firstWeekday, weeksOf } from './calendar.js';

describe('calendar', () => {
	it('counts over months, years and changes of the clocks', () => {
		expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
		expect(addDays('2026-03-29', 1)).toBe('2026-03-30');
		expect(addDays('2024-03-01', -1)).toBe('2024-02-29');
	});

	it('stays in the month it goes to', () => {
		expect(addMonths('2026-03-31', -1)).toBe('2026-02-28');
		expect(addMonths('2026-01-31', 1)).toBe('2026-02-28');
		expect(addMonths('2026-11-02', 12)).toBe('2027-11-02');
		expect(addMonths('2026-01-15', -1)).toBe('2025-12-15');
	});

	it('fills whole weeks from the day a week starts with', () => {
		const monday = weeksOf('2026-11-15', 1);
		expect(monday).toHaveLength(6);
		expect(monday[0]).toEqual([null, null, null, null, null, null, '2026-11-01']);
		expect(monday[5]?.slice(0, 2)).toEqual(['2026-11-30', null]);
		const sunday = weeksOf('2026-11-15', 0);
		expect(sunday).toHaveLength(5);
		expect(sunday[0]?.[0]).toBe('2026-11-01');
	});

	it('starts the week as the rider’s region does', () => {
		expect(firstWeekday('de-DE')).toBe(1);
		expect(firstWeekday('en-US')).toBe(0);
	});
});
