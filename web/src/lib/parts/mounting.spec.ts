import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { findKind, firstPlace, kindGroupsFor, mountPlaces, searchItems } from './mounting.js';

type Schemas = components['schemas'];
type ComponentType = Schemas['ComponentType'];

const usage = { distance: 1_240_000, moving_time: 0 };

function bike(id: string, bikeType: Schemas['BikeType']): Schemas['Bike'] {
	return {
		...empty.bike,
		id,
		name: id,
		bike_type: bikeType,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		is_default: false,
		usage
	};
}

function part(id: string, type: ComponentType, on?: [string, string]): Schemas['Component'] {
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
			on === undefined
				? null
				: {
						id: `m-${id}`,
						parent_id: on[0],
						slot: on[1],
						mounted_at: '2026-01-01T00:00:00Z',
						on_bike_since: null
					}
	};
}

function entry(
	key: ComponentType,
	slots: [string, ComponentType, Schemas['BikeType'][]?][] = [],
	kinds: Schemas['ServiceKind'][] = []
): Schemas['ComponentTypeEntry'] {
	return {
		...empty.componentType,
		key,
		slots: slots.map(([slot, type, bikes]) => ({
			key: slot,
			component_type: type,
			interface_kinds: [],
			bike_types: bikes ?? null
		})),
		counted_activity_types: [],
		service_kinds: kinds,
		interval_units: [],
		measure_alone: false,
		serviceable: true,
		subtype_overrides:
			key === 'fork' ? [{ subtype: 'rigid', serviceable: false, service_kinds: ['replace'] }] : []
	};
}

const types = [
	entry('bike', [
		['chain', 'chain'],
		['rear_wheel', 'rear_wheel'],
		['front_wheel', 'front_wheel'],
		['pads_front', 'pads'],
		['pads_rear', 'pads'],
		['fork', 'fork'],
		['rear_shock', 'rear_shock', ['full_suspension']]
	]),
	entry('fork', [], ['lower_leg_service']),
	entry('front_wheel', [['tire', 'tire']]),
	entry('rear_wheel', [
		['tire', 'tire'],
		['cassette', 'cassette']
	])
];
const bikes = [bike('Grinder', 'gravel'), bike('Enduro', 'full_suspension')];
const parts = [
	part('Chain B', 'chain', ['Grinder', 'chain']),
	part('Fork', 'fork', ['Grinder', 'fork']),
	part('Front', 'front_wheel', ['Grinder', 'front_wheel']),
	part('Rear', 'rear_wheel', ['Grinder', 'rear_wheel']),
	part('G-One', 'tire', ['Rear', 'tire']),
	part('Spare', 'chain')
];

describe('mountPlaces', () => {
	const places = (type: ComponentType) =>
		mountPlaces(type, bikes, parts, types).map((p) => [p.label, p.current?.name ?? null]);

	it('names the bike and what would come off', () => {
		expect(places('chain')).toEqual([
			['Grinder', 'Chain B'],
			['Enduro', null]
		]);
	});

	it('says which wheel or side', () => {
		expect(places('tire')).toEqual([
			['Grinder, rear wheel', 'G-One'],
			['Grinder, front wheel', null]
		]);
		expect(places('pads')).toContainEqual(['Grinder, front', null]);
		// Only ever on the rear wheel.
		expect(places('cassette')).toEqual([['Grinder', null]]);
	});

	it('leaves out slots a type of bike does not have', () => {
		expect(places('rear_shock')).toEqual([['Enduro', null]]);
	});
});

describe('kindGroupsFor', () => {
	const labels = (id: string) =>
		kindGroupsFor(id, { bikes, parts, types }).flatMap((group) => group.kinds.map((k) => k.label));

	it('lists only what the bike has a spot for', () => {
		expect(labels('Grinder')).toContain('Cassette');
		expect(labels('Grinder')).not.toContain('Rear shock');
		expect(labels('Enduro')).toContain('Rear shock');
		// No wheels on it yet.
		expect(labels('Enduro')).not.toContain('Cassette');
		expect(labels('Enduro')).not.toContain('Tire');
	});

	it('is empty for a bike that is gone', () => {
		expect(labels('Gone')).toEqual([]);
	});
});

describe('firstPlace', () => {
	it('prefers a free spot', () => {
		expect(firstPlace(mountPlaces('tire', bikes, parts, types))?.label).toBe(
			'Grinder, front wheel'
		);
		expect(firstPlace(mountPlaces('chain', bikes.slice(0, 1), parts, types))?.current?.name).toBe(
			'Chain B'
		);
		expect(firstPlace([])).toBeNull();
	});
});

describe('findKind', () => {
	it('tells a rigid fork from other forks', () => {
		expect(findKind('fork', 'rigid')?.label).toBe('Rigid fork');
		expect(findKind('fork', 'air')?.label).toBe('Suspension fork');
		expect(findKind('lubricant', null)).toBeNull();
	});
});

describe('catalog', () => {
	const item = (
		id: string,
		type: string,
		brand: string,
		model: string
	): Schemas['CatalogItem'] => ({
		...empty.catalogItem,
		id,
		type,
		brand,
		model,
		generic: false,
		verified: true,
		specs: {},
		interfaces: [],
		service_intervals: [],
		wear_limits: []
	});
	const items = [
		item('x12', 'chain', 'KMC', 'X12'),
		item('x11', 'chain', 'KMC', 'X11'),
		item('wax', 'lubricant', 'KMC', 'Wax')
	];

	it('finds parts by every word, but no wax', () => {
		expect(searchItems(items, 'kmc').map((i) => i.id)).toEqual(['x12', 'x11']);
		expect(searchItems(items, '12 km').map((i) => i.id)).toEqual(['x12']);
	});
});
