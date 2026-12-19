import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	buildHistory,
	formatDays,
	formatMeasurement,
	logEntry,
	ruleButton,
	ruleTitle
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
				slot: 'chain'
			},
			now
		);
		expect(entry).toMatchObject({
			date: 'Dec 1',
			text: 'Replaced Chain B on Gravel',
			part: { id: 'new', name: 'Chain C', isBike: false }
		});
	});
});
