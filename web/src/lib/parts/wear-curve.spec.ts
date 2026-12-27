import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import type { PartLife } from './part-life.js';
import type { PartView } from './part-page.js';
import {
	curveRange,
	curveStops,
	heightAt,
	lineAhead,
	nearestStop,
	readStop,
	restingReadout,
	ticks,
	wearCurve
} from './wear-curve.js';

type Schemas = components['schemas'];

/** One measurement per entry, a day apart: kilometres ridden and the value. */
function setup(
	measured: [km: number, value: number][],
	{
		wear = {},
		part = {},
		kind = 'chain_elongation',
		ridden = 1240
	}: {
		wear?: Partial<Schemas['Wear']>;
		part?: Partial<PartView['part']>;
		kind?: Schemas['MeasurementKind'];
		ridden?: number;
	} = {}
): [PartView, PartLife] {
	const at = (i: number) => new Date(Date.UTC(2026, 5, i + 1));
	const view = {
		part: {
			...empty.component,
			type: 'chain',
			serviceable: true,
			usage: { distance: ridden * 1000, moving_time: 0 },
			wear: [
				{
					kind,
					direction: 'grows',
					new_value: 0,
					limit: 0.5,
					limit_source: 'partcycle',
					limits: [{ ...empty.limit, source: 'partcycle', threshold: 0.5 }],
					worn: false,
					...wear
				}
			],
			...part
		},
		rules: [],
		services: [],
		measurements: measured.map(([, value], i) => ({
			kind,
			value,
			measured_at: at(i).toISOString()
		}))
	} as unknown as PartView;
	return [
		view,
		{ ridden: new Map(measured.map(([km], i) => [at(i).getTime(), km * 1000])), bikes: [] }
	];
}

describe('wearCurve', () => {
	it('goes on to the limit from a new part to the latest value', () => {
		const curve = wearCurve(
			...setup([
				[360, 0.1],
				[730, 0.15],
				[1110, 0.25]
			]),
			'metric'
		);
		expect(curve?.start).toEqual({ distance: 0, value: 0 });
		expect(curve?.measured.map((p) => p.distance)).toEqual([360_000, 730_000, 1_110_000]);
		expect(curve?.forecast).toBeCloseTo(2_220_000);
		expect([curve?.note, curve?.away]).toEqual(['Worn at about 2,200 km', '960 km from now']);
	});

	it('counts in miles', () => {
		const curve = wearCurve(...setup([[1110, 0.25]]), 'imperial');
		expect([curve?.note, curve?.away]).toEqual(['Worn at about 1,400 mi', '630 mi from now']);
	});

	it('needs two values where a new part has no fixed one', () => {
		const tire = { part: { type: 'tire' as const }, kind: 'tread_depth' as const };
		const wear = { new_value: null, limit: 1 };
		const one = wearCurve(...setup([[500, 3]], { ...tire, wear }), 'metric');
		expect(one?.forecast).toBeNull();
		expect(one?.away).toBe('Measure again later to see when it is worn');
		const two = wearCurve(
			...setup(
				[
					[500, 3],
					[1000, 2.5]
				],
				{ ...tire, wear }
			),
			'metric'
		);
		expect(two?.forecast).toBeCloseTo(2_500_000);
	});

	it('names each limit and says where the others are reached', () => {
		const limits = [
			{ ...empty.limit, source: 'manufacturer' as const, threshold: 0.8 },
			{ ...empty.limit, source: 'partcycle' as const, threshold: 0.5 },
			{ ...empty.limit, source: 'own' as const, threshold: 0.65 }
		];
		const wear = { limit: 0.8, limit_source: 'manufacturer' as const, limits };
		const measured: [number, number][] = [
			[1800, 0.35],
			[2600, 0.52]
		];
		const curve = wearCurve(...setup(measured, { wear, ridden: 2700 }), 'metric');
		expect(curve?.limitLabel).toBe('Limit, manufacturer');
		expect(curve?.otherLimits).toEqual([
			{
				value: 0.5,
				name: 'Recommended',
				label: 'Our recommendation, reached at about 2,500 km'
			},
			{ value: 0.65, name: 'Your own', label: 'Your own, reached at about 3,300 km' }
		]);
		// No second line on the active one.
		const same = limits.map((limit) => ({ ...limit, threshold: 0.8 }));
		const one = wearCurve(...setup(measured, { wear: { ...wear, limits: same } }), 'metric');
		expect(one?.otherLimits).toEqual([]);
	});

	it('forecasts nothing for a value that does not change, a worn or a retired part', () => {
		const flat: [number, number][] = [
			[500, 0],
			[1000, 0]
		];
		expect(wearCurve(...setup(flat), 'metric')?.forecast).toBeNull();
		const worn = wearCurve(...setup([[1000, 0.5]], { wear: { worn: true } }), 'metric');
		expect([worn?.forecast, worn?.note]).toEqual([null, 'Worn out']);
		const retired = wearCurve(
			...setup([[1000, 0.4]], { part: { retired_at: '2026-07-01T00:00:00Z' } }),
			'metric'
		);
		expect([retired?.forecast, retired?.note]).toEqual([null, '']);
	});

	it('says when the limit should be reached already', () => {
		expect(wearCurve(...setup([[1000, 0.45]]), 'metric')?.note).toBe('Probably worn by now');
	});

	it('is an example until something is measured, if it can be', () => {
		expect(wearCurve(...setup([]), 'metric')?.example).toBe(true);
		const gone = setup([], { part: { retired_at: '2026-07-01T00:00:00Z' } });
		expect(wearCurve(...gone, 'metric')).toBeNull();
		expect(wearCurve(...setup([], { part: { type: 'cassette', wear: [] } }), 'metric')).toBeNull();
	});
});

describe('curveStops', () => {
	const [view, life] = setup([
		[360, 0.1],
		[1110, 0.25]
	]);
	const day = (n: number) => new Date(Date.UTC(2026, 5, n));
	view.services = [
		{ kind: 'wax', performed_at: day(1).toISOString() }
	] as unknown as PartView['services'];
	life.bikes = [{ bike: 'Grinder', from: day(1), until: null }];
	const curve = wearCurve(view, life, 'metric');
	const stops = curve === null ? [] : curveStops(curve, 'metric');

	it('has one stop for all that happened at the same distance', () => {
		expect(stops[1]).toEqual({
			distance: 360_000,
			title: '360 km',
			bike: '',
			values: [0.1],
			lines: [
				{ text: 'Elongation 0.10 %', at: day(1) },
				{ text: 'Waxed', at: day(1) },
				{ text: 'Mounted on Grinder', at: day(1) }
			]
		});
	});

	it('goes from a new part over today to the limit', () => {
		expect(stops.map((s) => [s.title, s.bike, s.lines[0]?.text])).toEqual([
			['0 km', '', 'New, elongation 0.00 %'],
			['360 km', '', 'Elongation 0.10 %'],
			['1,110 km', 'Grinder', 'Elongation 0.25 %'],
			['1,240 km', 'Grinder', 'Now, probably 0.28 %'],
			['About 2,200 km', '', 'Limit of 0.50 % reached']
		]);
	});

	it('guesses no value of today for a worn part', () => {
		const worn = wearCurve(...setup([[1000, 0.5]], { wear: { worn: true } }), 'metric');
		const last = worn === null ? undefined : curveStops(worn, 'metric').at(-1);
		expect(last?.lines).toEqual([{ text: 'Now', at: null }]);
	});

	it('finds the closest one', () => {
		expect(nearestStop(stops, 700_000)).toBe(1);
		expect(nearestStop(stops, 9_000_000)).toBe(4);
		expect(nearestStop([], 0)).toBe(-1);
	});
});

describe('readStop', () => {
	const kind = 'chain_elongation';
	const at = new Date(2026, 5, 1);
	const stop = { distance: 360_000, title: '360 km', bike: 'Grinder', values: [], lines: [] };

	it('puts what was measured first', () => {
		const lines = [
			{ text: 'Elongation 0.12 %', at },
			{ text: 'Elongation 0.10 %', at },
			{ text: 'Waxed', at }
		];
		const read = readStop(kind, { ...stop, values: [0.12, 0.1], lines });
		expect(read.title).toBe('0.10 % at 360 km');
		expect(read.detail).toMatch(/^Elongation 0\.12 %, Waxed, Jun 1.*, on Grinder$/);
	});

	it('says what happened, or what is only a guess', () => {
		expect(readStop(kind, { ...stop, lines: [{ text: 'Waxed', at }] }).title).toBe(
			'Waxed at 360 km'
		);
		const guess = { ...stop, title: 'About 2,200 km', bike: '' };
		const lines = [{ text: 'Limit of 0.50 % reached', at: null }];
		expect(readStop(kind, { ...guess, lines })).toEqual({
			title: 'Limit of 0.50 % reached',
			detail: 'About 2,200 km'
		});
	});
});

describe('restingReadout', () => {
	const rest = (...args: Parameters<typeof setup>) => {
		const curve = wearCurve(...setup(...args), 'metric');
		return curve === null ? null : restingReadout(curve, curveStops(curve, 'metric'));
	};

	it('says when it is worn, else what was measured last', () => {
		expect(rest([[1110, 0.25]])).toEqual({
			title: 'Worn at about 2,200 km',
			detail: '960 km from now'
		});
		expect(rest([[1000, 0.5]], { wear: { worn: true } })).toEqual({
			title: 'Worn out',
			detail: '0.50 % at 1,000 km'
		});
		const gone = { part: { retired_at: '2026-07-01T00:00:00Z' } };
		expect(rest([[1000, 0.4]], gone)?.title).toBe('0.40 % at 1,000 km');
		const tire = { part: { type: 'tire' as const }, kind: 'tread_depth' as const };
		expect(rest([[500, 3]], { ...tire, wear: { new_value: null, limit: 1 } })).toEqual({
			title: '3 mm at 500 km',
			detail: 'Measure again later to see when it is worn'
		});
	});
});

describe('the drawn line', () => {
	it('ends at the edge when the limit is further away', () => {
		const curve = wearCurve(...setup([[1000, 0.25]]), 'metric');
		expect(curve && lineAhead(curve, 3_000_000)).toEqual({
			reached: true,
			to: { distance: 2_000_000, value: 0.5 }
		});
		expect(curve && lineAhead(curve, 1_500_000)).toEqual({
			reached: false,
			to: { distance: 1_500_000, value: 0.375 }
		});
	});

	it('has a height everywhere', () => {
		const line = [
			{ distance: 0, value: 0 },
			{ distance: 1000, value: 0.5 }
		];
		expect([-1, 500, 1000, 2000].map((at) => heightAt(line, at))).toEqual([0, 0.25, 0.5, 0.5]);
		expect(heightAt([], 0)).toBeNull();
	});
});

describe('curveRange', () => {
	it('covers the forecast, but not one far away', () => {
		const near = wearCurve(...setup([[1110, 0.25]]), 'metric');
		const far = wearCurve(...setup([[1110, 0.01]]), 'metric');
		expect(near && curveRange(near).distance).toBeGreaterThan(2_220_000);
		expect(far && curveRange(far).distance).toBeLessThan(5_000_000);
	});
});

describe('ticks', () => {
	it('takes round steps', () => {
		expect(ticks(0, 0.56, 3)).toEqual([0, 0.2, 0.4]);
		expect(ticks(0.8, 3.2, 3)).toEqual([1, 2, 3]);
		expect(ticks(0, 2.4, 4)).toEqual([0, 1, 2]);
		expect(ticks(1, 1, 3)).toEqual([]);
	});
});
