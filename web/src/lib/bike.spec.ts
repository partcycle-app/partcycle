import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import { buildNextUp, buildOverview, buildSubtree, partLabel } from './bike';
import { shapesOf, type BikeDrawing } from './components/bike/shapes';

type BikeDetail = components['schemas']['BikeDetail'];
type ComponentNode = components['schemas']['ComponentNode'];
type ComponentType = components['schemas']['ComponentType'];
type ServiceRule = components['schemas']['ServiceRule'];

const now = new Date('2026-12-19T12:00:00Z');

function node(
	id: string,
	type: ComponentType,
	name: string,
	slot: string,
	children: ComponentNode[] = [],
	serviceable = true
): ComponentNode {
	return {
		id,
		type,
		name,
		serviceable,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		usage: { distance: 7_310_000, moving_time: 0 },
		mount: {
			id: `m-${id}`,
			parent_id: 'p',
			slot,
			mounted_at: '2026-01-01T00:00:00Z',
			on_bike_since: null
		},
		components: children
	};
}

function rule(
	id: string,
	componentId: string,
	kind: ServiceRule['kind'],
	progress: number
): ServiceRule {
	return {
		id,
		component_id: componentId,
		kind,
		interval_source: 'own',
		options: [],
		interval_distance: 500_000,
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
			remaining_distance: Math.round((1 - progress) * 500_000),
			limiting: 'distance',
			progress,
			due: progress >= 1
		}
	};
}

const bike: BikeDetail = {
	id: 'bike',
	name: 'Gravel',
	initial_distance: 0,
	initial_moving_time: 0,
	created_at: '2026-01-01T00:00:00Z',
	is_default: true,
	usage: { distance: 12_480_000, moving_time: 0 },
	components: [
		node('chain', 'chain', 'Chain B', 'chain'),
		node('bb', 'bottom_bracket', 'GXP', 'bottom_bracket'),
		node('rear', 'rear_wheel', 'DT 1800', 'rear_wheel', [
			node('tire', 'tire', 'Race King 45', 'tire'),
			node('cassette', 'cassette', 'XT 11-42', 'cassette'),
			node('bl', 'bearing', 'Hub bearing', 'bearing_left')
		]),
		// A rigid fork: no maintenance.
		node('fork', 'fork', 'Grail fork', 'fork', [], false),
		node('front', 'front_wheel', 'DT 1800', 'front_wheel'),
		node('pads', 'pads', 'Pads', 'pads_front')
	]
};

const rules = [
	rule('r1', 'chain', 'wax', 1.02),
	rule('r2', 'tire', 'replace', 0.85),
	rule('r3', 'cassette', 'replace', 0.82),
	rule('r4', 'front', 'truing', 0.2),
	rule('other', 'someone-else', 'wax', 1.5)
];

describe('buildOverview', () => {
	const overview = buildOverview(bike, rules, 'metric', now);

	it('puts urgent groups first and opens only them', () => {
		expect(overview.groups.map((g) => [g.key, g.status, g.open])).toEqual([
			['drivetrain', 'due', true],
			['rear_wheel', 'soon', true],
			['front_wheel', 'ok', false],
			['brakes', 'ok', false],
			['frame', 'ok', false]
		]);
		expect(overview.parts).toBe(9);
	});

	it('sorts urgent rows first and describes them by their task', () => {
		const rear = overview.groups.find((g) => g.key === 'rear_wheel');
		expect(rear?.count).toBe('3 parts');
		expect(rear?.soon).toBe(1);
		expect(rear?.rows.map((r) => r.name)).toEqual(['Race King 45', 'DT 1800', 'Hub bearing']);
		expect(rear?.rows[0]).toMatchObject({ note: 'Tire: replace', value: '75 km left' });
		expect(rear?.rows[2]).toMatchObject({
			note: 'Bearing, left',
			value: '7,310 km ridden',
			left: null
		});
	});

	it('lists the cassette under drivetrain, though it sits on the wheel', () => {
		const drivetrain = overview.groups.find((g) => g.key === 'drivetrain');
		expect(drivetrain?.rows.map((r) => r.name)).toEqual(['Chain B', 'XT 11-42', 'GXP']);
	});

	it('sums up a group by the part that comes up first', () => {
		const [drivetrain, rear, front, brakes] = overview.groups;
		expect(drivetrain).toMatchObject({ summary: 'Chain B, 3 parts', value: 'Due', left: 0 });
		expect(rear).toMatchObject({ summary: 'Race King 45, 3 parts', value: '75 km left' });
		expect(front).toMatchObject({ summary: 'DT 1800, 1 part', value: '400 km left' });
		expect(brakes).toMatchObject({ summary: '1 part', value: null });
	});

	it('offers a rule only for parts that have none and could have one', () => {
		const template = (key: string, type: ComponentType, kind: ServiceRule['kind']) => ({
			key,
			component_type: type,
			kind,
			interval_source: 'partcycle' as const,
			options: [],
			optional: key === 'overhaul'
		});
		const { groups } = buildOverview(
			bike,
			rules,
			'metric',
			now,
			[],
			[
				template('wax', 'chain', 'wax'),
				template('check', 'bottom_bracket', 'check'),
				template('overhaul', 'bottom_bracket', 'overhaul'),
				template('legs', 'fork', 'lower_leg_service')
			]
		);
		const rows = groups.flatMap((g) => g.rows).filter((r) => r.suggested.length > 0);
		expect(rows).toMatchObject([
			{ id: 'bb', suggested: ['check'], note: 'Bottom bracket, no reminder' }
		]);
		expect(groups[0]?.summary).toBe('Chain B, 3 parts, 1 without a reminder');
	});

	it('puts the most urgent due part on the due card', () => {
		expect(overview.next?.task).toEqual({
			title: 'Wax Chain B',
			action: { label: 'Log wax', sheet: 'service', kind: 'wax' }
		});
	});

	it('knows where the drawing shows each part', () => {
		expect(overview.drawn).toEqual([
			{ id: 'chain', drawn: 'chain', status: 'due' },
			{ id: 'bb', drawn: 'bottom_bracket', status: 'ok' },
			{ id: 'rear', drawn: 'rear_wheel', status: 'ok' },
			{ id: 'tire', drawn: 'rear_tire', status: 'soon' },
			{ id: 'cassette', drawn: 'cassette', status: 'soon' },
			{ id: 'bl', drawn: 'rear_hub', status: 'ok' },
			{ id: 'fork', drawn: 'fork', status: 'ok' },
			{ id: 'front', drawn: 'front_wheel', status: 'ok' },
			{ id: 'pads', drawn: 'pads_front', status: 'ok' }
		]);
	});

	it('lists a rigid fork in the frame group without service actions', () => {
		const frame = overview.groups.find((g) => g.key === 'frame');
		expect(frame?.rows).toMatchObject([{ name: 'Grail fork', serviceable: false }]);
		const front = overview.groups.find((g) => g.key === 'front_wheel');
		expect(front?.count).toBe('1 part');
	});

	it('shows rules on the bike itself in the frame group', () => {
		const withBikeRule = buildOverview(bike, [rule('b', 'bike', 'clean', 1.1)], 'metric', now);
		const frame = withBikeRule.groups[0];
		expect(frame?.key).toBe('frame');
		expect(frame?.rows[0]).toMatchObject({ name: 'Frame', isBike: true, status: 'due' });
	});

	it('offers the slots without a part, except wheel bearings', () => {
		const slot = (
			key: string,
			type: ComponentType,
			bikes: ('hardtail' | 'full_suspension')[] | null = null
		) => ({
			key,
			component_type: type,
			interface_kinds: [],
			bike_types: bikes
		});
		const type = (key: ComponentType, slots: ReturnType<typeof slot>[]) => ({
			key,
			slots,
			counted_activity_types: [],
			service_kinds: [],
			measure_alone: false,
			serviceable: true,
			subtype_overrides: []
		});
		const types = [
			type('bike', [
				slot('chain', 'chain'),
				slot('pads_front', 'pads'),
				slot('pads_rear', 'pads'),
				slot('rear_shock', 'rear_shock', ['full_suspension'])
			]),
			type('rear_wheel', [
				slot('tire', 'tire'),
				slot('rotor', 'rotor'),
				slot('bearing_right', 'bearing')
			])
		];
		const { groups } = buildOverview({ ...bike, bike_type: 'gravel' }, [], 'metric', now, types);
		expect(groups.flatMap((g) => g.free)).toEqual([
			{ parent: 'rear', slot: 'rotor', type: 'rotor', label: 'Rotor' },
			{ parent: 'bike', slot: 'pads_rear', type: 'pads', label: 'Brake pads, rear' }
		]);
		expect(groups.find((g) => g.key === 'rear_wheel')?.count).toBe('3 parts, 1 free');

		const bare = {
			...bike,
			components: [node('rear', 'rear_wheel', 'DT 1800', 'rear_wheel')]
		};
		const wheel = [type('rear_wheel', [slot('cassette', 'cassette')])];
		const drivetrain = buildOverview(bare, [], 'metric', now, wheel).groups[0];
		expect(drivetrain).toMatchObject({
			key: 'drivetrain',
			free: [{ parent: 'rear', slot: 'cassette' }]
		});
	});

	it('groups fork and rear shock as suspension', () => {
		const trail: BikeDetail = {
			...bike,
			components: [
				node('fork', 'fork', 'Pike', 'fork'),
				node('shock', 'rear_shock', 'Float X', 'rear_shock')
			]
		};
		const { groups } = buildOverview(trail, [], 'metric', now);
		expect(groups.map((g) => g.key)).toEqual(['suspension']);
		expect(groups[0]?.label).toBe('Suspension');
		expect(groups[0]?.rows.map((r) => r.label)).toEqual(['Fork', 'Rear shock']);
	});
});

describe('partLabel', () => {
	it('adds the side for parts that come in pairs', () => {
		expect(partLabel('bearing', 'bearing_right')).toBe('Bearing, right');
		expect(partLabel('pads', 'pads_rear')).toBe('Brake pads, rear');
		expect(partLabel('brake', 'brake_front')).toBe('Brake, front');
		expect(partLabel('chain', 'chain')).toBe('Chain');
	});
});

describe('shapesOf', () => {
	const drawings: BikeDrawing[] = ['road', 'gravel', 'hardtail', 'full_suspension'];

	it.each(drawings)('draws every part of the %s bike but a missing shock', (drawing) => {
		const { drawn } = buildOverview(bike, [], 'metric', now);
		for (const part of drawn) {
			expect(shapesOf(drawing, part.drawn), part.drawn).not.toEqual([]);
		}
		expect(shapesOf(drawing, 'rear_shock').length > 0).toBe(drawing === 'full_suspension');
	});
});

describe('buildSubtree', () => {
	it('lists what hangs on a part, urgent first, with depth', () => {
		const flat = (n: ComponentNode, parent: string): components['schemas']['Component'][] => [
			{
				...n,
				mount: {
					id: `m-${n.id}`,
					parent_id: parent,
					slot: n.mount?.slot ?? '',
					mounted_at: '2026-01-01T00:00:00Z',
					on_bike_since: null
				}
			},
			...n.components.flatMap((c) => flat(c, n.id))
		];
		const parts = bike.components.flatMap((c) => flat(c, 'bike'));
		const rows = buildSubtree('rear', parts, rules, 'metric', now);
		expect(rows.map((r) => [r.name, r.depth, r.status])).toEqual([
			['Race King 45', 0, 'soon'],
			['XT 11-42', 0, 'soon'],
			['Hub bearing', 0, 'ok']
		]);
		expect(buildSubtree('chain', parts, rules, 'metric', now)).toEqual([]);
	});
});

describe('buildNextUp', () => {
	const part = (id: string, type: ComponentType, parent: string | null) => ({
		...node(id, type, id, type),
		mount:
			parent === null
				? null
				: {
						id: `m-${id}`,
						parent_id: parent,
						slot: type,
						mounted_at: '2026-01-01T00:00:00Z',
						on_bike_since: null
					}
	});
	const parts = [
		part('chain', 'chain', 'bike'),
		part('wheel', 'rear_wheel', 'bike'),
		part('tire', 'tire', 'wheel'),
		part('spare tire', 'tire', null),
		part('spare chain', 'chain', null)
	];

	it('lists parts of all bikes by what comes up first, with spares for those to replace', () => {
		const rows = buildNextUp(
			[bike],
			parts,
			[
				rule('1', 'chain', 'wax', 0.4),
				rule('2', 'tire', 'replace', 0.9),
				rule('3', 'bike', 'clean', 1.1),
				rule('4', 'spare chain', 'wax', 0.2)
			],
			'metric',
			now
		);
		expect(rows.map((r) => [r.name, r.bike, r.next, r.spares])).toEqual([
			['Frame', 'Gravel', 'Clean', null],
			['tire', 'Gravel', 'Replace', 1],
			['chain', 'Gravel', 'Wax', null]
		]);
	});
});
