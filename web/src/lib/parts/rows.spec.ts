import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { buildSubtree } from './rows.js';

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
		...empty.component,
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
		...empty.rule,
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
			...empty.status,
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
	...empty.bike,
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
		expect(rows.map((r) => [r.name, r.depth, r.status, r.upNext])).toEqual([
			['Race King 45', 0, 'soon', 'Replace'],
			['XT 11-42', 0, 'soon', 'Replace'],
			['Hub bearing', 0, 'ok', 'Left, no reminder']
		]);
		// A rigid fork gets no service, so nothing is missing either.
		expect(buildSubtree('bike', parts, rules, 'metric', now)).toContainEqual(
			expect.objectContaining({ name: 'Grail fork', upNext: 'Fork' })
		);
		expect(buildSubtree('chain', parts, rules, 'metric', now)).toEqual([]);
	});
});
