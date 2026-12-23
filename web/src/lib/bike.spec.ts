import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import { buildOverview, buildSubtree, findPart, markersOf, partLabel, targetOf } from './bike';
import { placeMarkers } from './components/bike/layout';
import { anchors } from './components/bike/anchors';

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
		mount: { id: `m-${id}`, parent_id: 'p', slot, mounted_at: '2026-01-01T00:00:00Z' },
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
		// A rigid fork: no maintenance, but the front wheel sits in it.
		node(
			'fork',
			'fork',
			'Grail fork',
			'fork',
			[node('front', 'front_wheel', 'DT 1800', 'front_wheel')],
			false
		),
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
		expect(rear?.summary).toBe('DT 1800');
		expect(rear?.soon).toBe(2);
		expect(rear?.rows.map((r) => r.name)).toEqual([
			'Race King 45',
			'XT 11-42',
			'DT 1800',
			'Hub bearing'
		]);
		expect(rear?.rows[0]?.detail).toBe('Replace · ~75 km left');
		expect(rear?.rows[3]?.detail).toBe('Bearing, left · 7,310 km');
	});

	it('gives single parts a marker and wheels a group marker with a count', () => {
		const byAnchor = Object.fromEntries(overview.markers.map((m) => [m.anchor, m]));
		expect(byAnchor.chain).toMatchObject({
			status: 'due',
			text: 'Chain due',
			label: 'Chain B: due, wax',
			target: { part: 'chain' }
		});
		expect(byAnchor.rear_wheel).toMatchObject({
			status: 'soon',
			text: 'Tire soon +1',
			target: { group: 'rear_wheel' }
		});
		expect(byAnchor.front_wheel?.status).toBe('ok');
		// The rigid fork holds the front wheel but has no marker of its own.
		expect(byAnchor.fork).toBeUndefined();
		expect(byAnchor.pads_front?.text).toBe('Pads OK');
	});

	it('lists a rigid fork in the frame group without service actions', () => {
		const frame = overview.groups.find((g) => g.key === 'frame');
		expect(frame?.rows).toMatchObject([{ name: 'Grail fork', serviceable: false }]);
		const front = overview.groups.find((g) => g.key === 'front_wheel');
		expect(front?.summary).toBe('DT 1800');
	});

	it('shows rules on the bike itself in the frame group', () => {
		const withBikeRule = buildOverview(
			bike,
			[rule('b', 'bike', 'brake_bleed', 1.1)],
			'metric',
			now
		);
		const frame = withBikeRule.groups[0];
		expect(frame?.key).toBe('frame');
		expect(frame?.rows[0]).toMatchObject({ name: 'Frame', isBike: true, status: 'due' });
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

	it('marks fork and rear shock where the drawing shows them', () => {
		const trail: BikeDetail = {
			...bike,
			components: [
				node('fork', 'fork', 'Pike', 'fork'),
				node('shock', 'rear_shock', 'Float X', 'rear_shock')
			]
		};
		const { markers } = buildOverview(
			trail,
			[rule('s', 'shock', 'air_can_service', 1.1)],
			'metric',
			now
		);
		expect(markers.map((m) => [m.anchor, m.text])).toEqual([
			['fork', 'Fork OK'],
			['rear_shock', 'Rear shock due']
		]);
		const anchorsOf = (drawing: keyof typeof anchors) =>
			placeMarkers(markers, anchors[drawing]).map((p) => p.marker.anchor);
		expect(anchorsOf('full_suspension')).toEqual(['rear_shock', 'fork']);
		expect(anchorsOf('hardtail')).toEqual(['fork']);
		expect(anchorsOf('gravel')).toEqual([]);
	});
});

describe('partLabel', () => {
	it('adds the side for parts that come in pairs', () => {
		expect(partLabel('bearing', 'bearing_right')).toBe('Bearing, right');
		expect(partLabel('pads', 'pads_rear')).toBe('Brake pads, rear');
		expect(partLabel('chain', 'chain')).toBe('Chain');
	});
});

describe('placeMarkers', () => {
	it('keeps pills apart and inside the drawing', () => {
		const { markers } = buildOverview(bike, rules, 'metric', now);
		const placed = placeMarkers(markers, anchors.gravel);
		const pills = placed.flatMap((p) => (p.pill === null ? [] : [p.pill]));
		expect(pills).toHaveLength(2);
		for (const pill of pills) {
			expect(pill.x).toBeGreaterThanOrEqual(4);
			expect(pill.x + pill.width).toBeLessThanOrEqual(356);
		}
		for (const a of pills) {
			for (const b of pills) {
				if (a !== b && a.y === b.y) {
					expect(a.x + a.width <= b.x || b.x + b.width <= a.x).toBe(true);
				}
			}
		}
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
					mounted_at: '2026-01-01T00:00:00Z'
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

describe('hover coupling between tree and drawing', () => {
	const overview = buildOverview(bike, rules, 'metric', now);
	const marker = (anchor: string) => overview.markers.find((m) => m.anchor === anchor);

	it('finds where a part sits in the tree', () => {
		expect(findPart(overview.groups, 'tire')).toEqual({ group: 'rear_wheel', part: 'tire' });
		expect(findPart(overview.groups, 'nowhere')).toBeNull();
	});

	it('lights the own marker of a part, or its wheel', () => {
		expect([...markersOf(overview, { group: 'drivetrain', part: 'chain' })]).toEqual(['chain']);
		expect([...markersOf(overview, { group: 'rear_wheel', part: 'tire' })]).toEqual(['rear_wheel']);
		// The rigid fork has no marker; nothing lights up.
		expect([...markersOf(overview, { group: 'frame', part: 'fork' })]).toEqual([]);
		expect([...markersOf(overview, null)]).toEqual([]);
	});

	it('lights every marker of a group from its header', () => {
		expect([...markersOf(overview, { group: 'drivetrain' })].sort()).toEqual([
			'bottom_bracket',
			'chain'
		]);
	});

	it('maps a marker back to its row or group', () => {
		const chain = marker('chain');
		const rear = marker('rear_wheel');
		expect(chain && targetOf(overview, chain)).toEqual({ group: 'drivetrain', part: 'chain' });
		expect(rear && targetOf(overview, rear)).toEqual({ group: 'rear_wheel' });
	});
});
