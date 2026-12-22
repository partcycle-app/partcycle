import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	buildHistory,
	byMonth,
	formatDays,
	formatMeasurement,
	logEntry,
	ruleButton,
	ruleTitle,
	wearGauge
} from './part';

type ServiceRule = components['schemas']['ServiceRule'];

const now = new Date('2026-12-19T12:00:00Z');

function rule(patch: Partial<ServiceRule>): ServiceRule {
	return {
		id: 'r',
		component_id: 'c',
		kind: 'wax',
		notify: true,
		deferral: 'allowed',
		push_back_unit: 'distance',
		starts_at: '2026-01-01T00:00:00Z',
		created_at: '2026-01-01T00:00:00Z',
		status: {
			counted_from: '2026-01-01T00:00:00Z',
			distance: 0,
			moving_time: 0,
			deferred: { count: 0, distance: 0, moving_time: 0, days: 0 },
			limiting: 'distance',
			progress: 0,
			due: false
		},
		...patch
	};
}

describe('ruleTitle', () => {
	it('names the task and every interval', () => {
		expect(ruleTitle(rule({ interval_distance: 500_000 }), 'metric')).toBe('Wax every 500 km');
		expect(
			ruleTitle(
				rule({ kind: 'sealant_refresh', interval_distance: 400_000, interval_days: 90 }),
				'metric'
			)
		).toBe('Top up sealant every 400 km or 3 months');
	});
});

describe('formatDays', () => {
	it('uses the largest even unit', () => {
		expect(formatDays(365)).toBe('1 year');
		expect(formatDays(14)).toBe('2 weeks');
		expect(formatDays(10)).toBe('10 days');
	});
});

describe('ruleButton', () => {
	it('offers measuring where a measurement decides', () => {
		expect(
			ruleButton(
				rule({ kind: 'replace', deferral: 'measure_instead', measured_by: 'chain_elongation' })
			)
		).toEqual({ label: 'Measure', measure: true });
		expect(ruleButton(rule({ kind: 'sealant_refresh' }))).toEqual({
			label: 'Top up',
			measure: false
		});
	});
});

describe('buildHistory', () => {
	it('merges services, lone measurements and mounts, newest first', () => {
		const history = buildHistory(
			[
				{
					id: 's1',
					component_id: 'c',
					kind: 'wax',
					performed_at: '2026-12-10T10:00:00Z',
					created_at: '2026-12-10T10:00:00Z',
					measurements: [
						{
							id: 'm1',
							component_id: 'c',
							service_id: 's1',
							kind: 'chain_elongation',
							value: 0.25,
							unit: 'percent',
							measured_at: '2026-12-10T10:00:00Z',
							created_at: '2026-12-10T10:00:00Z'
						}
					]
				}
			],
			[
				{
					id: 'm1',
					component_id: 'c',
					service_id: 's1',
					kind: 'chain_elongation',
					value: 0.25,
					unit: 'percent',
					measured_at: '2026-12-10T10:00:00Z',
					created_at: '2026-12-10T10:00:00Z'
				},
				{
					id: 'm2',
					component_id: 'c',
					kind: 'chain_elongation',
					value: 0.3,
					unit: 'percent',
					measured_at: '2026-12-15T10:00:00Z',
					created_at: '2026-12-15T10:00:00Z'
				}
			],
			[
				{
					id: 'mo',
					component_id: 'c',
					parent_id: 'bike',
					slot: 'chain',
					mounted_at: '2025-11-02T10:00:00Z',
					unmounted_at: '2026-10-01T10:00:00Z'
				}
			],
			(id) => (id === 'bike' ? 'Gravel' : '?'),
			now
		);
		expect(history.map((e) => [e.date, e.text])).toEqual([
			['Dec 15', 'Measured elongation 0.30 %'],
			['Dec 10', 'Waxed, measured 0.25 %'],
			['Oct 1', 'Unmounted from Gravel'],
			['Nov 2, 2025', 'Mounted on Gravel']
		]);
	});

	it('formats measurements in their unit', () => {
		expect(formatMeasurement('tread_depth', 1.25)).toBe('1.3 mm');
	});
});

describe('logEntry', () => {
	it('says which part was swapped for which', () => {
		const entry = logEntry(
			{
				kind: 'replaced',
				id: 'm2',
				at: '2026-12-01T09:00:00Z',
				component: { id: 'new', type: 'chain', name: 'Chain C' },
				replaced: { id: 'old', type: 'chain', name: 'Chain B' },
				replaced_mount_id: 'm1',
				parent: { id: 'bike', type: 'bike', name: 'Gravel' },
				slot: 'chain',
				bike: { id: 'bike', type: 'bike', name: 'Gravel' }
			},
			'bike',
			now
		);
		expect(entry).toMatchObject({
			date: 'Dec 1',
			text: 'Replaced Chain B on Gravel',
			part: { id: 'new', name: 'Chain C', isBike: false },
			elsewhere: null
		});
	});

	it('says where the part was when it was not on this bike', () => {
		const base = {
			kind: 'mounted' as const,
			id: 'm1',
			at: '2026-05-01T09:00:00Z',
			component: { id: 'c', type: 'chain' as const, name: 'Chain A' },
			parent: { id: 'other', type: 'bike' as const, name: 'Commuter' },
			slot: 'chain'
		};
		expect(
			logEntry({ ...base, bike: { id: 'other', type: 'bike', name: 'Commuter' } }, 'bike', now)
				.elsewhere
		).toBe('on Commuter');
		expect(logEntry({ ...base, bike: null }, 'bike', now).elsewhere).toBe('in stock');
	});
});

describe('wearGauge', () => {
	const chain = {
		kind: 'chain_elongation' as const,
		unit: 'percent' as const,
		direction: 'grows' as const,
		new_value: 0,
		limit: 0.5,
		first: { value: 0.1, measured_at: '2026-11-02T10:00:00Z' },
		latest: { value: 0.25, measured_at: '2026-12-10T10:00:00Z' },
		worn: false
	};

	it('fills the bar from a new part to the limit', () => {
		expect(wearGauge(chain, now)).toEqual({
			label: 'Elongation',
			value: '0.25 % / 0.50 %',
			note: 'Measured Dec 10 · warn at 0.40 %',
			used: 0.5,
			warnAt: 0.8,
			status: 'ok'
		});
	});

	it('starts shrinking parts at their first measurement', () => {
		const pads = {
			...chain,
			kind: 'pad_thickness' as const,
			unit: 'mm' as const,
			direction: 'shrinks' as const,
			new_value: null,
			limit: 0.5,
			first: { value: 4, measured_at: '2026-06-01T10:00:00Z' },
			latest: { value: 1, measured_at: '2026-12-10T10:00:00Z' }
		};
		expect(wearGauge(pads, now)).toMatchObject({ used: 3 / 3.5, status: 'soon' });
	});

	it('has no bar without a limit and an empty one before measuring', () => {
		expect(wearGauge({ ...chain, kind: 'tread_depth', limit: null }, now)).toBeNull();
		expect(wearGauge({ ...chain, first: null, latest: null }, now)).toMatchObject({
			used: 0,
			note: 'Not measured yet'
		});
	});
});

describe('byMonth', () => {
	const entry = (id: string, at: string) => ({
		id,
		at: new Date(at),
		date: '',
		text: 'Waxed',
		part: { id: 'chain', name: 'Chain B', isBike: false },
		elsewhere: null
	});

	it('puts entries under one heading per month, newest first', () => {
		const months = byMonth([
			entry('a', '2026-12-14T12:00:00Z'),
			entry('b', '2026-12-02T12:00:00Z'),
			entry('c', '2026-11-28T12:00:00Z'),
			entry('d', '2025-12-20T12:00:00Z')
		]);
		expect(months.map((m) => [m.label, m.entries.map((e) => e.id)])).toEqual([
			['December 2026', ['a', 'b']],
			['November 2026', ['c']],
			['December 2025', ['d']]
		]);
	});
});
