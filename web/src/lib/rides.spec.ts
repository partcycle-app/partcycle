import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	byPeriod,
	formatElevation,
	rideFigures,
	rideWhen,
	sourceLabel,
	timeRange,
	withOlder
} from './rides';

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

describe('withOlder', () => {
	// "e" is the newest; pages of two rides.
	const [a, b, c, d, e] = ['a', 'b', 'c', 'd', 'e'].map((id, i) => ride(id, at(2026, 12, i + 1)));
	const ids = (first: (Activity | undefined)[], loaded: (Activity | undefined)[]): string =>
		withOlder(first as Activity[], loaded as Activity[])
			.map((r) => r.id)
			.join('');

	it('adds the older rides that were loaded before', () => {
		expect(ids([e, d], [])).toBe('ed');
		expect(ids([e, d], [e, d, c, b])).toBe('edcb');
	});

	it('lists a ride once after a newer one was deleted', () => {
		expect(ids([e, c], [e, d, c, b])).toBe('ecb');
	});

	it('leaves no gap after a new ride came in', () => {
		expect(ids([e, d], [d, c, b, a])).toBe('edcba');
	});

	it('orders rides with the same start by id', () => {
		const twin = ride('c2', c?.started_at ?? '');
		expect(ids([e, twin], [e, twin, c, b])).toBe('ec2cb');
	});

	it('is empty when nothing is left', () => {
		expect(ids([], [e, d])).toBe('');
	});
});

describe('byPeriod', () => {
	const labels = (rides: Activity[], now: Date): [string, string[]][] =>
		byPeriod(rides, now).map((p) => [p.label, p.rides.map((r) => r.id)]);

	it('splits this week, last week and months, with the year only for past years', () => {
		// A Wednesday.
		const now = new Date(2026, 11, 23, 18);
		expect(
			labels(
				[
					ride('a', at(2026, 12, 21)),
					ride('b', at(2026, 12, 20)),
					ride('c', at(2026, 12, 14)),
					ride('d', at(2026, 12, 13)),
					ride('e', at(2026, 11, 30)),
					ride('f', at(2025, 12, 31))
				],
				now
			)
		).toEqual([
			['This week', ['a']],
			['Last week', ['b', 'c']],
			['Earlier in December', ['d']],
			['November', ['e']],
			['December 2025', ['f']]
		]);
	});

	it('keeps a week together over the turn of the month', () => {
		const now = new Date(2026, 11, 3);
		expect(labels([ride('a', at(2026, 12, 1)), ride('b', at(2026, 11, 30))], now)).toEqual([
			['This week', ['a', 'b']]
		]);
	});

	it('names the month alone without newer rides', () => {
		expect(labels([ride('a', at(2026, 12, 1))], new Date(2026, 11, 23))).toEqual([
			['December', ['a']]
		]);
	});
});

describe('times and labels', () => {
	it('formats the time range and the day', () => {
		const start = at(2026, 12, 14, 7, 12);
		expect(timeRange(start, 3 * 3600 + 36 * 60)).toBe('07:12–10:48');
		expect(rideWhen({ started_at: start, elapsed_time: 60 }, new Date(2026, 11, 21))).toBe(
			'Mon, Dec 14, 07:12–07:13'
		);
	});

	it('names the source and where Intervals got the ride', () => {
		expect(sourceLabel('fit')).toBe('FIT upload');
		expect(sourceLabel('intervals', 'GARMIN_CONNECT')).toBe('Intervals.icu, from Garmin Connect');
		expect(sourceLabel('intervals', 'SOMETHING')).toBe('Intervals.icu, from SOMETHING');
	});

	it('formats elevation in the unit system', () => {
		expect(formatElevation(1240, 'metric')).toBe('1,240 m');
		expect(formatElevation(100, 'imperial')).toBe('328 ft');
	});
});

describe('rideFigures', () => {
	const now = new Date(2026, 11, 24, 12);

	it('sums this month and the last one', () => {
		const rides = [
			ride('a', at(2026, 12, 21)),
			ride('b', at(2026, 12, 1, 0, 5)),
			ride('c', at(2026, 11, 30, 23))
		];
		expect(rideFigures(rides[0], rides, 'metric', now).map((f) => f.value)).toEqual([
			'Dec 21, 10 km',
			'2 rides, 20 km',
			'1 ride, 10 km'
		]);
	});

	it('says so without rides', () => {
		expect(rideFigures(undefined, [], 'metric', now).map((f) => f.value)).toEqual([
			'None yet',
			'No rides',
			'No rides'
		]);
	});
});
