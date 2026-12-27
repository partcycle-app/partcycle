import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { ruleTitle } from './texts.js';

type ServiceRule = components['schemas']['ServiceRule'];

function rule(patch: Partial<ServiceRule>): ServiceRule {
	return {
		...empty.rule,
		id: 'r',
		component_id: 'c',
		kind: 'wax',
		interval_source: 'own',
		options: [],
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
