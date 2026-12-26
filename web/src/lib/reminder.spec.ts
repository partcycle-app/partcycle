import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import {
	newReminder,
	reminderChoices,
	reminderKinds,
	reminderRule,
	reminderText
} from './reminder';

type Schemas = components['schemas'];

const types: Schemas['ComponentTypeEntry'][] = [
	{
		key: 'chain',
		slots: [],
		counted_activity_types: [],
		service_kinds: ['wax', 'lube', 'clean', 'replace'],
		measure_alone: true,
		serviceable: true,
		subtype_overrides: []
	},
	{
		key: 'fork',
		slots: [],
		counted_activity_types: [],
		service_kinds: ['lower_leg_service', 'replace'],
		measure_alone: false,
		serviceable: true,
		subtype_overrides: [{ subtype: 'rigid', serviceable: false, service_kinds: ['replace'] }]
	}
];
const templates: Schemas['RuleTemplate'][] = [
	{
		key: 'chain_wax',
		component_type: 'chain',
		kind: 'wax',
		interval_source: 'manufacturer',
		interval_distance: 400_000,
		options: [
			{ source: 'manufacturer', maker: 'Silca', interval_distance: 400_000 },
			{ source: 'partcycle', interval_distance: 300_000 }
		]
	}
];

describe('reminderKinds', () => {
	it('offers wax or lube, not both', () => {
		const chain = { type: 'chain' as const };
		expect(reminderKinds(chain, types, [])).toEqual(['wax', 'lube', 'clean', 'replace']);
		expect(reminderKinds(chain, types, ['wax'])).toEqual(['clean', 'replace']);
		expect(reminderKinds(chain, types, ['lube', 'clean'])).toEqual(['replace']);
	});

	it('offers nothing for a rigid fork', () => {
		expect(reminderKinds({ type: 'fork', subtype: 'rigid' }, types, [])).toEqual([]);
	});
});

describe('a reminder', () => {
	it('starts with the usual interval and can use another', () => {
		const wax = newReminder('wax', templates, 'metric');
		expect(reminderText(wax, templates, 'metric')).toBe('Every 400 km, manufacturer');
		expect(reminderRule(wax, templates, 'metric')).toEqual({
			template: 'chain_wax',
			interval_source: 'manufacturer'
		});
		expect(reminderChoices('wax', templates, 'metric')).toMatchObject([
			{ source: 'manufacturer', note: 'Silca', value: '400 km' },
			{ source: 'partcycle', value: '300 km' },
			{ source: 'own', value: null }
		]);
		const own = { ...wax, source: 'own' as const, texts: { distance: '350' } };
		expect(reminderText(own, templates, 'metric')).toBe('Every 350 km, your own');
		expect(reminderRule(own, templates, 'metric')).toMatchObject({
			kind: 'wax',
			interval_distance: 350_000
		});
	});

	it('needs an interval where nothing is suggested', () => {
		const lube = newReminder('lube', templates, 'metric');
		expect(lube.source).toBe('own');
		expect(reminderRule(lube, templates, 'metric')).toBeNull();
	});
});
