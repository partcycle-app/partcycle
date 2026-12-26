import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	customAmount,
	defaultKind,
	deferralBody,
	deferralBudget,
	deferralPresets,
	nextDue,
	momentProblem,
	parseMeasurement,
	ruleToPushBack,
	sheetKinds,
	stepValue,
	stockFor,
	findProducts,
	waxesOf,
	waxFormOf
} from './service';

type Component = components['schemas']['Component'];
type ServiceRule = components['schemas']['ServiceRule'];
type RuleStatus = components['schemas']['RuleStatus'];

const now = new Date('2026-12-19T12:00:00Z');

function rule(patch: Partial<ServiceRule>, status: Partial<RuleStatus> = {}): ServiceRule {
	return {
		id: 'r',
		component_id: 'c',
		kind: 'wax',
		interval_source: 'own',
		options: [],
		notify: true,
		deferral: 'allowed',
		push_back_unit: 'distance',
		starts_at: '2026-01-01T00:00:00Z',
		created_at: '2026-01-01T00:00:00Z',
		...patch,
		status: {
			counted_from: '2026-01-01T00:00:00Z',
			distance: 0,
			moving_time: 0,
			deferred: { count: 0, distance: 0, moving_time: 0, days: 0 },
			limiting: 'distance',
			progress: 0,
			due: false,
			...status
		}
	};
}

function part(id: string, patch: Partial<Component> = {}): Component {
	return {
		id,
		type: 'chain',
		name: id,
		serviceable: true,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		usage: { distance: 0, moving_time: 0 },
		mount: null,
		...patch
	};
}

describe('sheetKinds', () => {
	it('offers the kinds of the type, without replace, and Measure where measured alone', () => {
		expect(
			sheetKinds({ service_kinds: ['wax', 'lube', 'clean', 'replace'], measure_alone: true })
		).toEqual(['wax', 'lube', 'clean', 'measure']);
		expect(sheetKinds({ service_kinds: ['pad_check', 'replace'], measure_alone: false })).toEqual([
			'pad_check'
		]);
	});
});

describe('defaultKind', () => {
	const kinds = sheetKinds({
		service_kinds: ['wax', 'lube', 'clean', 'replace'],
		measure_alone: true
	});

	it('takes the requested kind when it is offered', () => {
		expect(defaultKind(kinds, [], 'lube')).toBe('lube');
		expect(defaultKind(kinds, [], 'truing')).toBe('wax');
	});

	it('preselects the most urgent rule', () => {
		const rules = [
			rule({ id: 'a', kind: 'clean' }, { progress: 0.9 }),
			rule({ id: 'b', kind: 'lube' }, { progress: 1.1, due: true })
		];
		expect(defaultKind(kinds, rules, null)).toBe('lube');
	});

	it('preselects Measure for rules settled by measuring', () => {
		const rules = [
			rule({ kind: 'replace', deferral: 'measure_instead' }, { progress: 1, due: true })
		];
		expect(defaultKind(kinds, rules, null)).toBe('measure');
	});
});

describe('measurement field', () => {
	it('steps from the latest value when empty, then by the step', () => {
		expect(stepValue('chain_elongation', '', 1, 0.3)).toBe('0.30');
		expect(stepValue('chain_elongation', '0.30', 1, 0.3)).toBe('0.35');
		expect(stepValue('pad_thickness', '0.0', -1, null)).toBe('0.0');
		expect(stepValue('rotor_thickness', '', -1, null)).toBe('1.8');
	});

	it('reads numbers with a comma or point', () => {
		expect(parseMeasurement('')).toBeNull();
		expect(parseMeasurement('0,35')).toBe(0.35);
		expect(parseMeasurement('.5')).toBe(0.5);
		expect(parseMeasurement('abc')).toBeNaN();
	});
});

describe('stockFor', () => {
	it('lists unmounted, active parts of the same type, least ridden first', () => {
		const parts = [
			part('self'),
			part('used', { usage: { distance: 800_000, moving_time: 0 } }),
			part('new'),
			part('mounted', {
				mount: {
					id: 'm',
					parent_id: 'b',
					slot: 'chain',
					mounted_at: '2026-01-01T00:00:00Z',
					on_bike_since: null
				}
			}),
			part('retired', { retired_at: '2026-06-01T00:00:00Z' }),
			part('tire', { type: 'tire' })
		];
		expect(stockFor({ id: 'self', type: 'chain' }, parts).map((p) => p.id)).toEqual([
			'new',
			'used'
		]);
	});
});

describe('push back', () => {
	it('offers presets in the unit of the limiting interval', () => {
		const km = rule({ interval_distance: 400_000 });
		expect(deferralPresets(km, 'metric').map((p) => p.label)).toEqual([
			'100 km',
			'250 km',
			'500 km'
		]);
		expect(deferralPresets(km, 'imperial')[0]?.amount).toBe(160_934);

		const days = rule({ kind: 'sealant_refresh', interval_days: 90, push_back_unit: 'days' });
		expect(deferralPresets(days, 'metric').map((p) => p.label)).toEqual([
			'1 week',
			'2 weeks',
			'1 month'
		]);
		expect(deferralBody(days, 14)).toEqual({ extend_days: 14 });
	});

	it('limits brakes to half an interval per cycle', () => {
		const brakes = rule(
			{ kind: 'brake_bleed', deferral: 'limited', interval_days: 120, push_back_unit: 'days' },
			{ deferred: { count: 1, distance: 0, moving_time: 0, days: 30 } }
		);
		expect(deferralBudget(brakes)).toBe(30);
		expect(deferralPresets(brakes, 'metric').map((p) => [p.label, p.disabled])).toEqual([
			['2 weeks', false],
			['1 month', false],
			['3 months', true]
		]);
		expect(deferralBudget(rule({ interval_distance: 1000 }))).toBeNull();
	});

	it('previews the next due point, catching up an overdue rule first', () => {
		const overdue = rule(
			{ interval_days: 90, push_back_unit: 'days' },
			{ due_by: '2026-12-15T12:00:00Z', due: true }
		);
		expect(nextDue(overdue, 14, 'metric', now)).toEqual({
			value: 'Jan 2, 2027',
			detail: 'in 14 days'
		});

		const ahead = rule({ interval_distance: 400_000 }, { remaining_distance: 50_000 });
		expect(nextDue(ahead, 250_000, 'metric', now)).toEqual({ value: '300 km', detail: 'left' });
		const late = rule({ interval_distance: 400_000 }, { remaining_distance: -20_000 });
		expect(nextDue(late, 100_000, 'metric', now).value).toBe('100 km');
	});

	it('converts custom amounts to API units', () => {
		expect(customAmount('distance', 120, 'metric')).toBe(120_000);
		expect(customAmount('moving_time', 2.5, 'metric')).toBe(9000);
		expect(customAmount('days', 10, 'imperial')).toBe(10);
	});
});

describe('ruleToPushBack', () => {
	const kinds = sheetKinds({ service_kinds: ['wax', 'lube', 'clean'], measure_alone: true });
	const wax = rule({ id: 'wax', kind: 'wax' }, { progress: 1.2, due: true });
	const clean = rule({ id: 'clean', kind: 'clean' }, { progress: 0.9 });

	it('takes the rule of the chosen kind', () => {
		expect(ruleToPushBack(kinds, [wax, clean], 'clean')?.id).toBe('clean');
	});

	it('falls back to the most urgent rule for any other kind', () => {
		expect(ruleToPushBack(kinds, [clean, wax], 'lube')?.id).toBe('wax');
		expect(ruleToPushBack(kinds, [clean, wax], 'measure')?.id).toBe('wax');
	});

	it('offers nothing while no rule can be pushed back', () => {
		const rules = [
			rule({ kind: 'wax' }, { progress: 0.2 }),
			rule({ kind: 'clean', deferral: 'measure_instead' }, { progress: 1, due: true }),
			rule({ kind: 'replace' }, { progress: 1, due: true })
		];
		expect(ruleToPushBack(kinds, rules, 'wax')).toBeUndefined();
	});
});

describe('waxesOf', () => {
	const item = (id: string, subtype: string, brand: string, model: string, generic = false) => ({
		id,
		type: 'lubricant',
		subtype,
		brand,
		model,
		generic,
		verified: true,
		specs: {},
		interfaces: [],
		service_intervals: [],
		wear_limits: []
	});
	const catalog = [
		item('silca', 'hot_wax', 'Silca', 'Secret Chain Blend'),
		item('ufo', 'drip_wax', 'CeramicSpeed', 'UFO Drip All Conditions'),
		item('any', 'hot_wax', 'Generic', 'Hot wax', true),
		item('msw', 'hot_wax', 'Molten Speed Wax', 'Molten Speed Wax'),
		item('wet', 'wet', 'Finish Line', 'Wet')
	];

	it('lists one form, any other wax first', () => {
		expect(waxesOf(catalog, 'hot_wax')).toEqual([
			{ id: 'any', label: 'Other hot wax', other: true },
			{ id: 'msw', label: 'Molten Speed Wax', other: false },
			{ id: 'silca', label: 'Silca Secret Chain Blend', other: false }
		]);
		expect(waxFormOf(catalog[1])).toBe('drip_wax');
		expect(waxFormOf(catalog[4])).toBeNull();
	});

	it('finds products by any of their words and always offers the other one', () => {
		const ids = (query: string) =>
			findProducts(waxesOf(catalog, 'hot_wax'), query).map((p) => p.id);
		expect(ids(' ')).toEqual(['any', 'msw', 'silca']);
		expect(ids('chain sil')).toEqual(['silca', 'any']);
		expect(ids('hot wax')).toEqual(['any']);
	});
});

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
