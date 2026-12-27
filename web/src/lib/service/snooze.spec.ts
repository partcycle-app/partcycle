import { describe, expect, it } from 'vitest';
import type { components } from '#lib/api/schema.js';
import {
	chosenItems,
	formatWhen,
	overdue,
	snoozeItems,
	snoozePresets,
	validUntil
} from './snooze.js';

type DueItem = components['schemas']['DueItem'];

const due: DueItem = {
	rule_id: 'r1',
	component_id: 'c1',
	component: 'Chain B',
	bike: 'Grinder',
	kind: 'wax',
	counted_from: '2026-12-01T00:00:00Z',
	never_serviced: false,
	distance: 410_000,
	moving_time: 50_000,
	days: 20,
	interval_distance: 400_000,
	interval_moving_time: null,
	interval_days: null
};

// Saturday, 20 Dec 2026, 18:30 local time.
const now = new Date(2026, 11, 20, 18, 30);

describe('overdue', () => {
	it('uses the interval that made the rule due', () => {
		expect(overdue(due, 'metric')).toBe('10 km over');
		expect(
			overdue({ ...due, interval_distance: 1_000_000, interval_days: 16, days: 20 }, 'metric')
		).toBe('4 days over');
		expect(overdue({ ...due, distance: 400_000 }, 'metric')).toBe('due now');
	});
});

describe('snoozeItems', () => {
	it('lists due rules by part and action', () => {
		const items = snoozeItems(
			{
				kind: 'service_due',
				items: [due, { ...due, rule_id: 'r2', component: 'Rear tire', kind: 'sealant_refresh' }]
			},
			'metric',
			now
		);
		expect(items).toEqual([
			{ id: 'r1', title: 'Chain B, wax', detail: '10 km over' },
			{ id: 'r2', title: 'Rear tire, top up sealant', detail: '10 km over' }
		]);
	});

	it('lists worn parts by measurement', () => {
		const [item] = snoozeItems(
			{
				kind: 'part_worn',
				items: [
					{
						component_id: 'c1',
						component: 'Chain B',
						bike: null,
						measurement: 'chain_elongation',
						value: 0.75,
						limit: 0.5,
						unit: 'percent'
					}
				]
			},
			'metric',
			now
		);
		expect(item).toEqual({ id: 'c1', title: 'Chain B, replace', detail: 'Elongation 0.75 %' });
	});
});

describe('presets', () => {
	it('remind at 08:00 local time', () => {
		const [tomorrow, threeDays, week] = snoozePresets(now);
		expect(tomorrow.until).toEqual(new Date(2026, 11, 21, 8));
		expect(threeDays?.until).toEqual(new Date(2026, 11, 23, 8));
		expect(week?.until).toEqual(new Date(2026, 11, 27, 8));
	});

	it('name the weekday within a week, the date after', () => {
		expect(formatWhen(new Date(2026, 11, 21, 8), now)).toBe('Mon 08:00');
		expect(formatWhen(new Date(2026, 11, 27, 8), now)).toBe('Sun, Dec 27 08:00');
	});

	it('stay within what the API takes', () => {
		expect(validUntil(new Date(now.getTime() + 10 * 60_000), now)).toBe(false);
		expect(validUntil(new Date(2026, 11, 21, 8), now)).toBe(true);
		expect(validUntil(new Date(2027, 0, 25), now)).toBe(false);
	});
});

describe('chosenItems', () => {
	const all = [
		{ id: 'a', title: '', detail: '' },
		{ id: 'b', title: '', detail: '' }
	];
	it('sends nothing when all are ticked', () => {
		expect(chosenItems(all, ['b', 'a'])).toBeUndefined();
		expect(chosenItems(all, ['a'])).toEqual(['a']);
	});
});
