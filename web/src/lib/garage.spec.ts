import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import { buildGarage, ruleDetail, taskAction, taskTitle } from './garage';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];
type ServiceRule = components['schemas']['ServiceRule'];

const now = new Date('2026-12-19T12:00:00Z');

function bike(id: string, name: string, km: number): Bike {
	return {
		id,
		name,
		brand: 'Canyon',
		model: 'Grail',
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		is_default: false,
		usage: { distance: km * 1000, moving_time: 0 }
	};
}

function part(id: string, name: string, parent: string | null): Component {
	return {
		id,
		type: 'chain',
		name,
		serviceable: true,
		initial_distance: 0,
		initial_moving_time: 0,
		created_at: '2026-01-01T00:00:00Z',
		usage: { distance: 0, moving_time: 0 },
		mount:
			parent === null
				? null
				: {
						id: `m-${id}`,
						parent_id: parent,
						slot: 'chain',
						mounted_at: '2026-01-01T00:00:00Z',
						on_bike_since: null
					}
	};
}

function rule(
	id: string,
	componentId: string,
	kind: ServiceRule['kind'],
	progress: number,
	remainingKm: number | null
): ServiceRule {
	return {
		id,
		component_id: componentId,
		kind,
		interval_source: 'own',
		options: [],
		interval_distance: remainingKm === null ? null : 400_000,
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
			remaining_distance: remainingKm === null ? null : remainingKm * 1000,
			limiting: 'distance',
			progress,
			due: progress >= 1
		}
	};
}

describe('buildGarage', () => {
	it('leaves out the rules of retired parts and bikes', () => {
		// The lists only have what is in use; the rules come for everything.
		const rules = [rule('r1', 'retired-part', 'wax', 1.2, -80), rule('r2', 'a', 'wax', 1.1, -40)];
		const garage = buildGarage(
			[bike('b', 'Grail', 0)],
			[part('a', 'Chain A', 'b')],
			rules,
			'metric',
			now
		);
		expect(garage.tasks.map((task) => task.name)).toEqual(['Chain A']);
	});
});

describe('taskTitle', () => {
	it('names the part where the kind needs one', () => {
		expect(taskTitle('wax', 'Chain B')).toBe('Wax Chain B');
		expect(taskTitle('sealant_refresh', 'Rear tire')).toBe('Top up sealant in Rear tire');
		expect(taskTitle('sealant_refresh', null)).toBe('Top up sealant');
		expect(taskTitle('brake_bleed', 'Front brake')).toBe('Bleed Front brake');
		expect(taskTitle('clean', null)).toBe('Clean');
		expect(taskTitle('hub_service', 'Rear wheel')).toBe('Hub service Rear wheel');
	});
});

describe('ruleDetail', () => {
	it('says what is left or overdue', () => {
		expect(ruleDetail(rule('r', 'c', 'wax', 1.02, -10), 'metric', now)).toBe('10 km over');
		expect(ruleDetail(rule('r', 'c', 'wax', 0.9, 300), 'metric', now)).toBe('300 km left');
		expect(ruleDetail(rule('r', 'c', 'wax', 0.9, 300), 'imperial', now)).toBe('186 mi left');
	});

	it('names the interval that comes due first', () => {
		const byDate = rule('r', 'c', 'sealant_refresh', 1.1, null);
		byDate.status.due_by = '2026-12-14T12:00:00Z';
		byDate.status.limiting = 'days';
		byDate.status.remaining_distance = 300_000;
		expect(ruleDetail(byDate, 'metric', now)).toBe('5 days over');
		byDate.status.due_by = '2026-12-20T13:00:00Z';
		expect(ruleDetail(byDate, 'metric', now)).toBe('1 day left');
		byDate.status.due_by = '2026-12-19T13:00:00Z';
		expect(ruleDetail(byDate, 'metric', now)).toBe('due today');
	});
});

describe('taskAction', () => {
	it('logs a service, measures or swaps', () => {
		expect(taskAction(rule('r', 'c', 'wax', 1, 0))).toEqual({
			label: 'Log wax',
			sheet: 'service',
			kind: 'wax'
		});
		expect(taskAction(rule('r', 'c', 'replace', 1, 0))).toMatchObject({ sheet: 'swap' });
		expect(
			taskAction({
				...rule('r', 'c', 'replace', 1, 0),
				deferral: 'measure_instead',
				measured_by: 'chain_elongation'
			})
		).toEqual({ label: 'Measure', sheet: 'service', kind: 'measure' });
	});
});

describe('buildGarage', () => {
	const bikes = [bike('b1', 'Gravel', 12_480), bike('b2', 'MTB', 6_210)];
	// Chain B hangs on a wheel-less drivetrain part to test nesting: b1 <- d1 <- c1.
	const parts = [
		part('d1', 'Drivetrain', 'b1'),
		part('c1', 'Chain B', 'd1'),
		part('t1', 'Rear tire', 'b2')
	];
	const rules = [
		rule('r1', 'c1', 'wax', 1.02, -10),
		rule('r2', 't1', 'sealant_refresh', 0.85, 300),
		rule('r3', 'b2', 'clean', 0.2, null),
		rule('r4', 'b1', 'clean', 1.3, null)
	];
	const garage = buildGarage(bikes, parts, rules, 'metric', now);

	it('lists due before soon, most used up first, and skips OK rules', () => {
		expect(garage.tasks.map((t) => [t.title, t.bikeName, t.status])).toEqual([
			['Clean', 'Gravel', 'due'],
			['Wax Chain B', 'Gravel', 'due'],
			['Top up sealant in Rear tire', 'MTB', 'soon']
		]);
	});

	it('counts tasks per bike through nested mounts', () => {
		expect(garage.bikes).toEqual([
			{
				id: 'b1',
				name: 'Gravel',
				type: null,
				distance: '12,480 km',
				due: 2,
				soon: 0,
				status: 'due',
				tracked: true,
				drawn: [{ id: 'c1', drawn: 'chain', status: 'due' }]
			},
			{
				id: 'b2',
				name: 'MTB',
				type: null,
				distance: '6,210 km',
				due: 0,
				soon: 1,
				status: 'soon',
				tracked: true,
				drawn: []
			}
		]);
	});
});
