import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import type { PartLife } from './part-life.js';
import type { PartView } from './part-page.js';
import { curveRange, ticks, wearCurve } from './wear-curve.js';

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
			wear: [{ kind, direction: 'grows', new_value: 0, limit: 0.5, worn: false, ...wear }],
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
		expect(curve?.note).toBe('Worn at about 2,200 km, 960 km from now');
	});

	it('counts in miles', () => {
		const curve = wearCurve(...setup([[1110, 0.25]]), 'imperial');
		expect(curve?.note).toBe('Worn at about 1,400 mi, 630 mi from now');
	});

	it('needs two values where a new part has no fixed one', () => {
		const tire = { part: { type: 'tire' as const }, kind: 'tread_depth' as const };
		const wear = { new_value: null, limit: 1 };
		const one = wearCurve(...setup([[500, 3]], { ...tire, wear }), 'metric');
		expect(one?.forecast).toBeNull();
		expect(one?.note).toBe('Measure again later to see when it is worn');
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
