import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { buildStock, stockFor } from './stock.js';

type Schemas = components['schemas'];

const now = new Date('2026-12-19T12:00:00Z');

const usage = { distance: 2_210_000, moving_time: 0 };

function part(
	id: string,
	type: Schemas['ComponentType'],
	parent: { id: string; slot: string } | null,
	more: Partial<Schemas['Component']> = {}
): Schemas['Component'] {
	return {
		...empty.component,
		id,
		type,
		name: id,
		serviceable: true,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		usage,
		mount:
			parent === null
				? null
				: {
						id: `m-${id}`,
						parent_id: parent.id,
						slot: parent.slot,
						mounted_at: '2026-01-01T00:00:00Z',
						on_bike_since: null
					},
		...more
	};
}

const bike: Schemas['Bike'] = {
	...empty.bike,
	id: 'b1',
	name: 'Grinder',
	is_default: true,
	initial_distance: 0,
	initial_moving_time: 0,
	created_at: '2026-01-01T00:00:00Z',
	usage
};

const waxDue: Schemas['ServiceRule'] = {
	...empty.rule,
	id: 'r1',
	component_id: 'Old chain',
	kind: 'wax',
	interval_source: 'own',
	options: [],
	interval_distance: 500_000,
	notify: true,
	deferral: 'allowed',
	push_back_unit: 'distance',
	starts_at: '2026-01-01T00:00:00Z',
	created_at: '2026-01-01T00:00:00Z',
	status: {
		...empty.status,
		counted_from: '2026-01-01T00:00:00Z',
		distance: 0,
		moving_time: 0,
		deferred: { count: 0, distance: 0, moving_time: 0, days: 0 },
		remaining_distance: -10_000,
		limiting: 'distance',
		progress: 1.02,
		due: true
	}
};

function chain(id: string, patch: Partial<Schemas['Component']> = {}): Schemas['Component'] {
	return {
		...empty.component,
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

const stock = buildStock(
	[bike],
	[
		part('Chain 10', 'chain', null, { brand: 'KMC', model: 'X12' }),
		part('Chain 9', 'chain', null, { usage: { distance: 0, moving_time: 0 } }),
		part('Spare wheel', 'rear_wheel', null),
		part('Spare tire', 'tire', { id: 'Spare wheel', slot: 'tire' }),
		part('Wheel', 'rear_wheel', { id: 'b1', slot: 'rear_wheel' }),
		part('Tire', 'tire', { id: 'Wheel', slot: 'tire' }),
		part('Old chain', 'chain', null, { retired_at: '2026-11-02T10:00:00Z' })
	],
	[waxDue],
	'metric',
	now
);

describe('stockFor', () => {
	it('lists unmounted, active parts of the same type, least ridden first', () => {
		const parts = [
			chain('self'),
			chain('used', { usage: { distance: 800_000, moving_time: 0 } }),
			chain('new'),
			chain('mounted', {
				mount: {
					id: 'm',
					parent_id: 'b',
					slot: 'chain',
					mounted_at: '2026-01-01T00:00:00Z',
					on_bike_since: null
				}
			}),
			chain('retired', { retired_at: '2026-06-01T00:00:00Z' }),
			chain('tire', { type: 'tire' })
		];
		expect(stockFor({ id: 'self', type: 'chain' }, parts).map((p) => p.id)).toEqual([
			'new',
			'used'
		]);
	});
});

describe('buildStock', () => {
	it('splits parts by where they are and groups them by what they are', () => {
		const names = (place: keyof typeof stock): [string, string[]][] =>
			stock[place].map((group) => [group.label, group.rows.map((row) => row.name)]);
		expect(names('stock')).toEqual([
			['Chains', ['Chain 9', 'Chain 10']],
			['Tires', ['Spare tire']],
			['Wheels', ['Spare wheel']]
		]);
		expect(names('mounted')).toEqual([
			['Tires', ['Tire']],
			['Wheels', ['Wheel']]
		]);
		expect(names('retired')).toEqual([['Chains', ['Old chain']]]);
	});

	it('says what a part is, where it sits and how far it went', () => {
		const lines = Object.values(stock)
			.flat()
			.flatMap((group) => group.rows.map((row) => [row.about, row.ridden]));
		expect(lines).toEqual([
			['Chain', 'New'],
			['KMC X12', '2,210 km ridden'],
			['On Spare wheel, tire', '2,210 km ridden'],
			['Rear wheel', '2,210 km ridden'],
			['On Grinder, tire', '2,210 km ridden'],
			['On Grinder, rear wheel', '2,210 km ridden'],
			['Chain, retired Nov 2', '2,210 km ridden']
		]);
	});

	it('asks nothing of a retired part', () => {
		const row = stock.retired[0]?.rows[0];
		expect(row).toMatchObject({
			status: 'ok',
			next: null,
			nextKind: null,
			left: null,
			serviceable: false
		});
	});
});
