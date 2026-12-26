import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	findItem,
	findKind,
	mountPlaces,
	reminderRule,
	remindersFor,
	searchItems,
	suggestItems
} from './mounting';

type Schemas = components['schemas'];
type ComponentType = Schemas['ComponentType'];

const usage = { distance: 1_240_000, moving_time: 0 };

function bike(id: string, bikeType: Schemas['BikeType']): Schemas['Bike'] {
	return {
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
		id,
		type,
		name: id,
		serviceable: true,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		usage,
		mount: on && {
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
		key,
		slots: slots.map(([slot, type, bikes]) => ({
			key: slot,
			component_type: type,
			interface_kinds: [],
			bike_types: bikes ?? null
		})),
		counted_activity_types: [],
		service_kinds: kinds,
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

describe('findKind', () => {
	it('tells a rigid fork from other forks', () => {
		expect(findKind('fork', 'rigid')?.label).toBe('Rigid fork');
		expect(findKind('fork', 'air')?.label).toBe('Suspension fork');
		expect(findKind('lubricant', null)).toBeNull();
	});
});

describe('remindersFor', () => {
	const templates: Schemas['RuleTemplate'][] = [
		{
			key: 'fork_lower_leg_service',
			component_type: 'fork',
			kind: 'lower_leg_service',
			interval_source: 'manufacturer',
			interval_moving_time: 180_000,
			options: []
		}
	];

	it('suggests what fits the kind', () => {
		expect(remindersFor({ type: 'fork', subtype: null }, templates, types, 'metric')).toEqual([
			{
				kind: 'lower_leg_service',
				action: 'Service lower legs',
				note: 'Suggested every 50 h',
				template: 'fork_lower_leg_service',
				texts: { moving_time: '50', days: '' }
			}
		]);
		expect(remindersFor({ type: 'fork', subtype: 'rigid' }, templates, types, 'metric')).toEqual(
			[]
		);
	});

	it('offers the other services without an interval', () => {
		const chain = [entry('chain', [], ['wax', 'lube'])];
		expect(remindersFor({ type: 'chain', subtype: null }, [], chain, 'metric')).toMatchObject([
			{ kind: 'wax', template: null, texts: {} },
			{ kind: 'lube', note: 'Set your own interval' }
		]);
	});

	it('keeps the suggestion until its interval is changed', () => {
		const [legs] = remindersFor({ type: 'fork', subtype: null }, templates, types, 'imperial');
		if (legs === undefined) {
			throw new Error('no reminder');
		}
		expect(reminderRule(legs, { ...legs.texts }, 'metric')).toEqual({
			template: 'fork_lower_leg_service'
		});
		expect(reminderRule(legs, { ...legs.texts, moving_time: '40' }, 'metric')).toMatchObject({
			kind: 'lower_leg_service',
			interval_moving_time: 144_000,
			interval_days: null
		});
		expect(reminderRule(legs, { moving_time: '', days: '' }, 'metric')).toBeNull();
	});
});

describe('catalog', () => {
	const item = (
		id: string,
		type: string,
		brand: string,
		model: string
	): Schemas['CatalogItem'] => ({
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

	it('suggests only models of the type', () => {
		expect(suggestItems(items, 'chain', '').map((i) => i.id)).toEqual(['x11', 'x12']);
		expect(suggestItems(items, 'chain', '12 km').map((i) => i.id)).toEqual(['x12']);
		expect(suggestItems(items, 'chain', 'Homemade')).toEqual([]);
	});

	it('knows a typed model whatever its case', () => {
		expect(findItem(items, 'chain', ' kmc x12 ')?.id).toBe('x12');
		expect(findItem(items, 'cassette', 'KMC X12')).toBeNull();
	});
});
