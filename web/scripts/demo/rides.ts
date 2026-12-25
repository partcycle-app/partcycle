/**
 * The rides of the demo account: about 14 months up to yesterday, by a rider
 * from the south of Munich. Road bike on the road (and indoors in winter),
 * trail bike in the mountains, one bikepacking tour, one holiday on a rental
 * bike. The same day always gives the same rides.
 */
import type { components } from '../../src/lib/api/schema';
import type { BikeKey } from './garage.ts';

type ActivityType = components['schemas']['ActivityType'];

export const DAY = 86_400_000;
/** How far the demo data goes back. */
export const DAYS = 420;

export interface Ride {
	/** `null`: not one of the rider's bikes. */
	bike: BikeKey | null;
	type: ActivityType;
	name: string;
	start: Date;
	/** Metres. */
	distance: number;
	/** Seconds, without and with breaks. */
	movingTime: number;
	elapsedTime: number;
	/** Metres. */
	climb: number;
	from: { lat: number; lon: number } | null;
}

interface Route {
	name: string;
	km: number;
	kmh: number;
	climb: number;
	from: { lat: number; lon: number } | null;
	type: ActivityType;
}

const home = { lat: 48.09, lon: 11.53 };

const routes: Record<BikeKey | 'indoor', Route[]> = {
	gravel: [
		{ name: 'Isar gravel to Wolfratshausen', km: 52, kmh: 21, climb: 380 },
		{ name: 'Perlach forest loop', km: 34, kmh: 22, climb: 180 },
		{ name: 'Around Lake Starnberg', km: 68, kmh: 22, climb: 520 },
		{ name: 'Forstenried forest roads', km: 41, kmh: 22, climb: 260 }
	].map((route) => ({ ...route, type: 'gravel_ride', from: home })),
	road: [
		{ name: 'After-work loop', km: 38, kmh: 28, climb: 290 },
		{ name: 'Dietramszell loop', km: 64, kmh: 27.5, climb: 610 },
		{ name: 'Lake Ammersee and back', km: 92, kmh: 28, climb: 690 },
		{ name: 'Kesselberg pass', km: 124, kmh: 26.5, climb: 1240 }
	].map((route) => ({ ...route, type: 'ride', from: home })),
	indoor: [
		{ name: 'Indoor intervals', km: 31, kmh: 31, climb: 210 },
		{ name: 'Indoor endurance', km: 42, kmh: 32, climb: 260 }
	].map((route) => ({ ...route, type: 'virtual_ride', from: null })),
	hardtail: [
		{ name: 'Isar trails', km: 26, kmh: 14.5, climb: 420 },
		{ name: 'Grünwald forest trails', km: 22, kmh: 15.5, climb: 280 }
	].map((route) => ({ ...route, type: 'mtb_ride', from: home })),
	fully: [
		{ name: 'Blomberg trails', km: 24, kmh: 10.5, climb: 980, from: { lat: 47.75, lon: 11.51 } },
		{ name: 'Spitzingsee tour', km: 31, kmh: 11, climb: 1250, from: { lat: 47.66, lon: 11.89 } },
		{ name: 'Tegernsee trails', km: 28, kmh: 11.5, climb: 1080, from: { lat: 47.71, lon: 11.76 } }
	].map((route) => ({ ...route, type: 'mtb_ride' }))
};

/** Along the Danube, bags on the gravel bike. */
const tour: Route[] = [
	{ name: 'Danube tour 1: Passau to Linz', km: 98, climb: 420, from: { lat: 48.57, lon: 13.46 } },
	{ name: 'Danube tour 2: Linz to Ybbs', km: 76, climb: 310, from: { lat: 48.31, lon: 14.29 } },
	{ name: 'Danube tour 3: Ybbs to Krems', km: 61, climb: 290, from: { lat: 48.17, lon: 15.07 } },
	{ name: 'Danube tour 4: Krems to Vienna', km: 82, climb: 240, from: { lat: 48.41, lon: 15.6 } }
].map((route) => ({ ...route, kmh: 19, type: 'gravel_ride' }));

const holiday: Route[] = [
	{ name: 'Rental bike: Cap de Formentor', km: 58, climb: 980 },
	{ name: 'Rental bike: Sa Calobra', km: 104, climb: 2150 }
].map((route) => ({ ...route, kmh: 23.5, type: 'ride', from: { lat: 39.88, lon: 3.02 } }));

/** Mulberry32: random enough for a demo, and the same on every run. */
function randomNumbers(seed: number): () => number {
	let state = seed;
	return () => {
		state = (state + 0x6d2b79f5) | 0;
		let t = Math.imul(state ^ (state >>> 15), 1 | state);
		t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
		return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
	};
}

type Season = 'winter' | 'between' | 'summer';

function season(day: Date): Season {
	const month = day.getUTCMonth() + 1;
	if (month >= 11 || month <= 2) {
		return 'winter';
	}
	return month >= 5 && month <= 9 ? 'summer' : 'between';
}

/** How likely a ride is, and on what, in order of preference. */
const habits: Record<
	Season,
	Record<'weekend' | 'weekday', { rides: number; on: [keyof typeof routes, number][] }>
> = {
	winter: {
		weekend: {
			rides: 0.65,
			on: [
				['gravel', 0.6],
				['hardtail', 0.4]
			]
		},
		weekday: { rides: 0.3, on: [['indoor', 1]] }
	},
	between: {
		weekend: {
			rides: 0.75,
			on: [
				['gravel', 0.4],
				['road', 0.2],
				['fully', 0.25],
				['hardtail', 0.15]
			]
		},
		weekday: {
			rides: 0.28,
			on: [
				['road', 0.4],
				['gravel', 0.4],
				['hardtail', 0.2]
			]
		}
	},
	summer: {
		weekend: {
			rides: 0.85,
			on: [
				['fully', 0.4],
				['road', 0.3],
				['gravel', 0.25],
				['hardtail', 0.05]
			]
		},
		weekday: {
			rides: 0.35,
			on: [
				['road', 0.5],
				['gravel', 0.3],
				['hardtail', 0.2]
			]
		}
	}
};

/** The days of a trip starting on that date, the last time it was all over. */
function lastTrip(today: number, month: number, day: number, length: number): number[] {
	const year = new Date(today).getUTCFullYear();
	const thisYear = Date.UTC(year, month - 1, day);
	const first = thisYear + length * DAY <= today ? thisYear : Date.UTC(year - 1, month - 1, day);
	return Array.from({ length }, (_, i) => first + i * DAY);
}

/** Midnight UTC of the day `days` before `now`. */
export function daysBefore(now: Date, days: number): number {
	return Math.floor(now.getTime() / DAY) * DAY - days * DAY;
}

/** All rides, oldest first, at most one a day. */
export function demoRides(now: Date): Ride[] {
	const random = randomNumbers(29);
	const today = daysBefore(now, 0);
	const tourDays = lastTrip(today, 8, 10, tour.length);
	const holidayDays = lastTrip(today, 4, 20, holiday.length);
	const rides: Ride[] = [];

	const ride = (route: Route, bike: BikeKey | null, start: number): void => {
		// Another line through the forest, better or worse legs.
		const distance = Math.round(route.km * 1000 * (0.96 + 0.08 * random()));
		const kmh = route.kmh * (0.94 + 0.12 * random());
		const movingTime = Math.round(distance / (kmh / 3.6));
		const breaks = route.type === 'virtual_ride' ? 1 : 1.08 + 0.15 * random();
		rides.push({
			bike,
			type: route.type,
			name: route.name,
			start: new Date(start),
			distance,
			movingTime,
			elapsedTime: Math.round(movingTime * breaks),
			climb: Math.round(route.climb * (0.96 + 0.08 * random())),
			from: route.from
		});
	};

	for (let daysAgo = DAYS - 1; daysAgo >= 1; daysAgo--) {
		const midnight = daysBefore(now, daysAgo);
		// Draw for every day, so a trip does not change the days after it.
		const [rides_, which, route, time] = [random(), random(), random(), random()];
		const morning = midnight + (8 + 1.5 * time) * 3_600_000;

		const onTour = tour[tourDays.indexOf(midnight)];
		const onHoliday = holiday[holidayDays.indexOf(midnight)];
		if (onTour !== undefined) {
			ride(onTour, 'gravel', morning);
			continue;
		}
		if (onHoliday !== undefined) {
			ride(onHoliday, null, morning);
			continue;
		}

		const day = new Date(midnight);
		const weekend = day.getUTCDay() === 0 || day.getUTCDay() === 6;
		const habit = habits[season(day)][weekend ? 'weekend' : 'weekday'];
		if (rides_ >= habit.rides) {
			continue;
		}
		let left = which;
		const [choice] = habit.on.find(([, share]) => (left -= share) < 0) ?? habit.on[0] ?? [];
		if (choice === undefined) {
			continue;
		}
		// The longest road routes are for weekends.
		const options = weekend ? routes[choice] : routes[choice].slice(0, 2);
		const picked = options[Math.floor(route * options.length)];
		if (picked !== undefined) {
			const evening = midnight + (16 + 0.75 * time) * 3_600_000;
			ride(picked, choice === 'indoor' ? 'road' : choice, weekend ? morning : evening);
		}
	}
	return rides;
}
