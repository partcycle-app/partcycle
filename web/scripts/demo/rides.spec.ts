import { describe, expect, it } from 'vitest';
import { bikes } from './garage.ts';
import { DAY, DAYS, demoRides } from './rides.ts';

// In winter, in summer, and in the middle of the tour and the holiday.
const days = ['2026-12-23T21:00Z', '2027-06-30T03:00Z', '2027-08-12T12:00Z', '2027-04-21T00:01Z'];

describe.each(days)('demo rides on %s', (day) => {
	const now = new Date(day);
	const rides = demoRides(now);

	it('never overlap and are over by now', () => {
		const ends = rides.map((ride) => ride.start.getTime() + ride.elapsedTime * 1000);
		for (const [i, ride] of rides.entries()) {
			expect(ride.start.getTime()).toBeGreaterThan(ends[i - 1] ?? now.getTime() - (DAYS + 1) * DAY);
		}
		expect(ends.at(-1)).toBeLessThan(now.getTime());
	});

	it('suit the bike', () => {
		const types = {
			gravel: ['gravel_ride'],
			road: ['ride', 'virtual_ride'],
			hardtail: ['mtb_ride'],
			full_suspension: ['mtb_ride']
		};
		for (const { bike, type } of rides) {
			expect(bike === null ? ['ride'] : types[bikes[bike].type]).toContain(type);
		}
		expect(new Set(rides.map((ride) => ride.bike)).size).toBe(5);
	});

	it('are the same every time', () => {
		expect(demoRides(now)).toEqual(rides);
	});
});
