import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import {
	creditOf,
	guidanceText,
	newerGuidance,
	nextText,
	optionNote,
	ownText,
	parseOwn,
	ruleChoices,
	ruleEvery,
	ruleScale,
	shortcuts,
	undoChange
} from './rule-card.js';

type ServiceRule = components['schemas']['ServiceRule'];
type IntervalOption = components['schemas']['IntervalOption'];

const now = new Date('2026-12-25T12:00:00Z');
const silca: IntervalOption = {
	...empty.option,
	source: 'manufacturer',
	maker: 'Silca',
	interval_distance: 400_000
};
const ours: IntervalOption = {
	...empty.option,
	source: 'partcycle',
	interval_distance: 350_000,
	scope: 'general'
};
const own: IntervalOption = { ...empty.option, source: 'own', interval_distance: 500_000 };

function rule(
	patch: Partial<ServiceRule>,
	status: Partial<ServiceRule['status']> = {}
): ServiceRule {
	return {
		...empty.rule,
		id: 'r',
		component_id: 'c',
		kind: 'wax',
		interval_source: 'manufacturer',
		interval_distance: 400_000,
		options: [silca, ours, own],
		notify: true,
		deferral: 'allowed',
		push_back_unit: 'distance',
		starts_at: '2026-01-01T00:00:00Z',
		created_at: '2026-01-01T00:00:00Z',
		...patch,
		status: {
			...empty.status,
			counted_from: '2026-12-15T12:00:00Z',
			distance: 320_000,
			moving_time: 0,
			deferred: { count: 0, distance: 0, moving_time: 0, days: 0 },
			limiting: 'distance',
			progress: 0.8,
			due: false,
			...status
		}
	};
}

describe('ruleEvery', () => {
	it('says where the interval comes from', () => {
		expect(ruleEvery(rule({}), 'metric')).toBe('Every 400 km');
	});
});

describe('ruleChoices', () => {
	const texts = (r: ServiceRule) =>
		ruleChoices(r, 'metric').map((c) => [c.source, c.note, c.value]);

	it('lists all three', () => {
		expect(texts(rule({}))).toEqual([
			['manufacturer', 'Silca', '400 km'],
			['partcycle', 'General value', '350 km'],
			['own', 'Set by you', '500 km']
		]);
	});

	it('names whose work our recommendation is based on', () => {
		const zfc = { ...ours, credit: 'ZFC', source_url: 'https://example.com/tests' };
		const credited = rule({
			interval_source: 'partcycle',
			interval_distance: ours.interval_distance,
			options: [silca, zfc]
		});
		expect(texts(credited)[1]).toEqual(['partcycle', 'General value, based on ZFC', '350 km']);
		expect(creditOf(credited)).toEqual({ name: 'ZFC', url: 'https://example.com/tests' });
		expect(creditOf(rule({ interval_source: 'partcycle' }))).toBeNull();
	});

	it('does not name it while our recommendation is only on offer', () => {
		const zfc = { ...ours, credit: 'ZFC', source_url: 'https://example.com/tests' };
		const offered = rule({ options: [silca, zfc] });
		expect(texts(offered)[1]).toEqual(['partcycle', 'General value', '350 km']);
		expect(creditOf(offered)).toBeNull();
	});

	it('leaves out a maker without an interval', () => {
		expect(texts(rule({ interval_source: 'partcycle', options: [ours] }))).toEqual([
			['partcycle', 'Earlier value', '400 km'],
			['own', 'Not set yet', null]
		]);
		expect(
			texts(rule({ interval_source: 'own', interval_distance: 500_000, options: [own] }))
		).toEqual([['own', 'Set by you', '500 km']]);
	});

	it('says how far our recommendation reaches', () => {
		const note = (patch: Partial<IntervalOption>) => optionNote({ ...ours, ...patch });
		expect(note({ product_subtype: 'hot_wax' })).toBe('General value for hot wax');
		expect(note({ scope: 'brand' })).toBe('For this brand');
		expect(note({ scope: 'model' })).toBe('For this model');
		expect(note({ scope: 'model', product_subtype: 'hot_wax' })).toBe('For this product');
	});

	it('keeps the value of a rule when its source has a newer one', () => {
		const newer = { ...silca, maker: 'CeramicSpeed', interval_distance: 300_000 };
		const stale = rule({ options: [newer] });
		expect(texts(stale)[0]).toEqual(['manufacturer', 'Earlier value', '400 km']);
		expect(newerGuidance(stale)).toBe(newer);
		expect(guidanceText({ ...newer, product_subtype: 'drip_wax' }, 'metric')).toBe(
			'CeramicSpeed recommends every 300 km for drip wax.'
		);
		expect(newerGuidance(rule({}))).toBeNull();
	});
});

describe('ruleScale', () => {
	it('goes on to the longest interval', () => {
		const scale = ruleScale(rule({}), now);
		expect(scale?.used).toBeCloseTo(0.64);
		expect(scale?.due).toBeCloseTo(0.8);
		expect(scale?.marks.map((m) => [m.source, m.at, m.active])).toEqual([
			['manufacturer', 0.8, true],
			['partcycle', 0.7, false],
			['own', 1, false]
		]);
	});

	it('moves the active mark with what was pushed back', () => {
		const deferred = { count: 1, distance: 200_000, moving_time: 0, days: 0 };
		const scale = ruleScale(rule({ options: [silca] }, { deferred }), now);
		expect(scale).toMatchObject({ due: 1, marks: [{ at: 1, active: true }] });
		expect(scale?.used).toBeCloseTo(320 / 600);
	});

	it('leaves out other units and icons without room', () => {
		const yearly: IntervalOption = {
			...empty.option,
			source: 'manufacturer',
			maker: 'DT Swiss',
			interval_days: 365
		};
		const near: IntervalOption = { ...empty.option, source: 'own', interval_distance: 410_000 };
		const marks = ruleScale(
			rule({ interval_source: 'partcycle', options: [yearly, ours, near] }),
			now
		)?.marks;
		expect(marks?.map((m) => [m.source, m.icon])).toEqual([
			['partcycle', true],
			['own', false]
		]);
	});

	it('counts days since the last service', () => {
		const days = rule(
			{ interval_distance: null, interval_days: 20, options: [] },
			{ limiting: 'days' }
		);
		expect(ruleScale(days, now)?.used).toBeCloseTo(0.5);
	});
});

describe('undoChange', () => {
	it('goes back to the source or the own values', () => {
		expect(undoChange(rule({}))).toEqual({ interval_source: 'manufacturer' });
		expect(undoChange(rule({ interval_source: 'own', interval_distance: 500_000 }))).toEqual({
			interval_distance: 500_000,
			interval_moving_time: null,
			interval_days: null
		});
	});

	it('is not possible to a value the source no longer has', () => {
		expect(undoChange(rule({ options: [{ ...silca, interval_distance: 300_000 }] }))).toBeNull();
	});
});

describe('the own interval', () => {
	it('starts with the own value, else the active one', () => {
		expect(ownText(rule({}), 'distance', 'metric')).toBe('500');
		expect(ownText(rule({ options: [silca] }), 'distance', 'metric')).toBe('400');
		expect(ownText(rule({}), 'days', 'metric')).toBe('');
	});

	it('reads what was typed', () => {
		expect(parseOwn('1.200', 'distance', 'metric')).toBe(1_200_000);
		expect(parseOwn('50', 'moving_time', 'metric')).toBe(180_000);
		expect(parseOwn(' ', 'days', 'metric')).toBeNull();
		expect(parseOwn('0', 'days', 'metric')).toBeNaN();
		expect(parseOwn('soon', 'days', 'metric')).toBeNaN();
	});

	it('suggests round values around it', () => {
		expect(shortcuts('400', 'distance', 'wax')).toEqual(['300', '400', '500', '600']);
		expect(shortcuts('10000', 'distance', 'wax')).toEqual(['8000', '10000', '12000', '14000']);
		expect(shortcuts('', 'distance', 'lube')).toEqual(['400', '500', '600', '700']);
		expect(shortcuts('', 'distance', 'check')).toEqual(['4000', '5000', '6000', '7000']);
		expect(shortcuts('50', 'moving_time', 'lower_leg_service')).toEqual(['40', '50', '60', '70']);
	});

	it('counts what was ridden already', () => {
		expect(nextText(rule({}), 500_000, 'distance', 'metric', now)).toBe('Due in 180 km');
		expect(nextText(rule({}), 300_000, 'distance', 'metric', now)).toBe('Due at once');
	});
});
