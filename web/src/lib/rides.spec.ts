import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import { byMonth, formatElevation, rideWhen, sourceLabel, timeRange } from './rides';

type Activity = components['schemas']['Activity'];

// Local times, so the tests pass in any time zone.
const at = (y: number, m: number, d: number, h = 8, min = 0): string =>
	new Date(y, m - 1, d, h, min).toISOString();

function ride(id: string, startedAt: string): Activity {
	return {
		id,
		type: 'ride',
		started_at: startedAt,
		distance: 10_000,
		moving_time: 1800,
		elapsed_time: 2000,
		source: 'gpx',
		created_at: startedAt
	};
}

describe('byMonth', () => {
	it('groups newest-first rides by month, with the year only for past years', () => {
		const now = new Date(2026, 11, 21);
		const months = byMonth(
			[
				ride('a', at(2026, 12, 14)),
				ride('b', at(2026, 12, 1)),
				ride('c', at(2026, 11, 30)),
				ride('d', at(2025, 12, 31))
			],
			now
		);
		expect(months.map((m) => [m.label, m.rides.map((r) => r.id)])).toEqual([
			['December', ['a', 'b']],
			['November', ['c']],
			['December 2025', ['d']]
		]);
	});
});

describe('times and labels', () => {
	it('formats the time range and the day', () => {
		const start = at(2026, 12, 14, 7, 12);
		expect(timeRange(start, 3 * 3600 + 36 * 60)).toBe('07:12–10:48');
		expect(rideWhen({ started_at: start, elapsed_time: 60 }, new Date(2026, 11, 21))).toBe(
			'Mon, Dec 14 · 07:12–07:13'
		);
	});

	it('names the source and where Intervals got the ride', () => {
		expect(sourceLabel('fit')).toBe('FIT upload');
		expect(sourceLabel('intervals', 'GARMIN_CONNECT')).toBe('Intervals.icu · from Garmin Connect');
		expect(sourceLabel('intervals', 'SOMETHING')).toBe('Intervals.icu · from SOMETHING');
	});

	it('formats elevation in the unit system', () => {
		expect(formatElevation(1240, 'metric')).toBe('1,240 m');
		expect(formatElevation(100, 'imperial')).toBe('328 ft');
	});
});
