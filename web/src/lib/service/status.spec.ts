import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { ruleDetail, taskAction, taskTitle } from './status.js';

type ServiceRule = components['schemas']['ServiceRule'];

const now = new Date('2026-12-19T12:00:00Z');

function rule(
	id: string,
	componentId: string,
	kind: ServiceRule['kind'],
	progress: number,
	remainingKm: number | null
): ServiceRule {
	return {
		...empty.rule,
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
			...empty.status,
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

	it('says that the chain sounds dry, whatever is left', () => {
		const noted = rule('r', 'c', 'wax', 0.8, 100);
		noted.status.due = true;
		noted.status.noted_dry = {
			id: 'n',
			noted_at: '2026-12-18T10:00:00Z',
			distance: 300_000,
			moving_time: 0
		};
		expect(ruleDetail(noted, 'metric', now)).toBe('sounds dry');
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
