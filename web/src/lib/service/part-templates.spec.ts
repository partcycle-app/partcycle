import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { keepOffered, startsWithBrand, templatesFor } from './part-templates.js';

type Schemas = components['schemas'];

const option = (source: Schemas['IntervalSource'], hours: number): Schemas['IntervalOption'] => ({
	...empty.option,
	source,
	interval_moving_time: hours * 3600
});
const ours = option('partcycle', 125);
const damper: Schemas['RuleTemplate'] = {
	...empty.template,
	key: 'rear_shock_damper_service',
	component_type: 'rear_shock',
	kind: 'damper_service',
	interval_source: 'partcycle',
	interval_moving_time: 125 * 3600,
	options: [ours],
	specific: [
		{
			brand: 'RockShox',
			catalog_item_id: 'deluxe',
			interval_source: 'manufacturer',
			options: [option('manufacturer', 200), ours]
		},
		{
			brand: 'FOX',
			catalog_item_id: null,
			interval_source: 'manufacturer',
			options: [option('manufacturer', 100), ours]
		}
	]
};

it('knows a brand however it is written', () => {
	for (const typed of ['DT Swiss', 'DTSwiss ARC 1400', ' dt-swiss, ARC']) {
		expect(startsWithBrand(typed, 'DT Swiss'), typed).toBe(true);
	}
	for (const typed of ['', 'DT', 'DT Swissness', 'Built by DT Swiss']) {
		expect(startsWithBrand(typed, 'DT Swiss'), typed).toBe(false);
	}
});

describe('templatesFor', () => {
	const hours = (item: Parameters<typeof templatesFor>[2], typed: string) =>
		templatesFor([damper], 'rear_shock', item, typed).map((template) => [
			template.interval_source,
			(template.interval_moving_time ?? 0) / 3600
		]);

	it('takes the interval of the model, the brand, or the general one', () => {
		const deluxe = { id: 'deluxe', brand: 'RockShox', generic: false };
		expect(hours(deluxe, 'RockShox Deluxe')).toEqual([['manufacturer', 200]]);
		expect(hours({ ...deluxe, id: 'x', brand: 'FOX' }, 'FOX Float')).toEqual([
			['manufacturer', 100]
		]);
		expect(hours(null, 'Fox Float')).toEqual([['manufacturer', 100]]);
		// In words of one's own it counts as the brand at most.
		expect(hours(null, 'RockShox Deluxe something')).toEqual([['partcycle', 125]]);
		expect(hours(null, '')).toEqual([['partcycle', 125]]);
	});

	it('only has those for the kind of part', () => {
		expect(templatesFor([damper], 'fork', null, 'FOX')).toEqual([]);
	});
});

it('lets go of a source that the new brand has nothing from', () => {
	const maker = { kind: 'damper_service', source: 'manufacturer', texts: {} } as const;
	expect(keepOffered(maker, [damper])).toEqual({ ...maker, source: 'partcycle' });
	const fox = templatesFor([damper], 'rear_shock', null, 'FOX');
	expect(keepOffered(maker, fox)).toBe(maker);
	const own = { ...maker, source: 'own' } as const;
	expect(keepOffered(own, [damper])).toBe(own);
});
