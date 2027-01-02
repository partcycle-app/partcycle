import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import { formatMeasurement } from '#lib/service/texts.js';
import { buildHistory, byMonth, logEntry } from './history.js';

const now = new Date('2026-12-19T12:00:00Z');

const products = new Map([['silca', 'Silca Secret Chain Blend']]);

describe('buildHistory', () => {
	it('merges services, measurements and mounts, newest first', () => {
		const history = buildHistory(
			[
				{
					...empty.service,
					id: 's1',
					component_id: 'c',
					kind: 'wax',
					condition_before: null,
					wet_before: false,
					performed_at: '2026-12-10T10:00:00Z',
					created_at: '2026-12-10T10:00:00Z',
					product_id: 'silca',
					measurements: [
						{
							...empty.measurement,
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
					...empty.measurement,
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
					...empty.measurement,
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
					on_bike_since: null,
					unmounted_at: '2026-10-01T10:00:00Z'
				}
			],
			(id) => (id === 'bike' ? 'Gravel' : '?'),
			products,
			now
		);
		expect(history.map((e) => [e.date, e.text, e.icon])).toEqual([
			['Dec 15', 'Measured elongation 0.30 %', 'measure'],
			['Dec 10', 'Waxed', 'wax'],
			['Dec 10', 'Measured elongation 0.25 %', 'measure'],
			['Oct 1', 'Unmounted from Gravel', 'unmounted'],
			['Nov 2, 2025', 'Mounted on Gravel', 'mounted']
		]);
		expect(history[0]?.measured).toBe('Elongation 0.30 %');
		expect(history[1]?.measured).toBeNull();
		// Only a service can be corrected from here.
		expect(history.map((e) => e.service?.id)).toEqual([
			undefined,
			's1',
			undefined,
			undefined,
			undefined
		]);
		expect(history[1]?.service?.product).toBe('Silca Secret Chain Blend');
	});

	it('shows one day for a part older than its wheel', () => {
		const base = { component_id: 'c', on_bike_since: null };
		const history = buildHistory(
			[],
			[],
			[
				{
					...base,
					...empty.measurement,
					id: 'm2',
					parent_id: 'wheel',
					slot: 'cassette',
					mounted_at: '2026-10-01T10:00:00Z',
					on_bike_since: '2025-11-02T10:00:00Z',
					unmounted_at: '2026-12-01T10:00:00Z'
				},
				{
					...base,
					...empty.measurement,
					id: 'm1',
					parent_id: 'bike',
					slot: null,
					mounted_at: '2025-11-02T10:00:00Z',
					unmounted_at: '2026-10-01T10:00:00Z'
				}
			],
			(id) => (id === 'bike' ? 'Gravel' : 'DT 1800'),
			products,
			now
		);
		expect(history.map((e) => [e.date, e.text])).toEqual([
			['Dec 1', 'Unmounted from DT 1800'],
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
				...empty.measurement,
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
			products,
			now
		);
		expect(entry).toMatchObject({
			date: 'Dec 1',
			text: 'Replaced Chain B on Gravel',
			icon: 'replace',
			part: { id: 'new', name: 'Chain C', type: 'chain' as const, isBike: false },
			elsewhere: null
		});
	});

	it('says where the part was when it was not on this bike', () => {
		const base = {
			kind: 'mounted' as const,
			...empty.measurement,
			id: 'm1',
			at: '2026-05-01T09:00:00Z',
			component: { id: 'c', type: 'chain' as const, name: 'Chain A' },
			parent: { id: 'other', type: 'bike' as const, name: 'Commuter' },
			slot: 'chain'
		};
		expect(
			logEntry(
				{ ...base, bike: { id: 'other', type: 'bike', name: 'Commuter' } },
				'bike',
				products,
				now
			).elsewhere
		).toBe('on Commuter');
		expect(logEntry({ ...base, bike: null }, 'bike', products, now).elsewhere).toBe('in stock');
	});
});

describe('byMonth', () => {
	const entry = (id: string, at: string) => ({
		id,
		at: new Date(at),
		date: '',
		text: 'Waxed',
		icon: 'wax' as const,
		part: { id: 'chain', name: 'Chain B', type: 'chain' as const, isBike: false },
		measured: null,
		elsewhere: null,
		service: null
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
