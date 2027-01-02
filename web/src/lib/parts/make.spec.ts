import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { findItem, makeFields, suggestBrands, suggestModels, withBrand } from './make.js';

type CatalogItem = components['schemas']['CatalogItem'];

const item = (
	id: string,
	type: string,
	brand: string,
	model: string,
	generic = false,
	category: CatalogItem['category'] = null,
	subtype: CatalogItem['subtype'] = null
): CatalogItem => ({
	...empty.catalogItem,
	id,
	type,
	brand,
	model,
	generic,
	category,
	subtype,
	verified: true,
	specs: {},
	interfaces: [],
	service_intervals: [],
	wear_limits: []
});
const items = [
	item('x12', 'chain', 'KMC', 'X12'),
	item('x9', 'chain', 'KMC', 'X9'),
	item('hg', 'chain', 'Shimano', 'CN-HG701'),
	item('any', 'chain', 'Generic', '12-speed chain', true),
	item('wax', 'lubricant', 'Silca', 'Wax'),
	item('arc', 'rear_wheel', 'DT Swiss', 'ARC 1400'),
	item('any-tire', 'tire', 'Generic', '700C tubeless tire', true),
	item('albert', 'tire', 'Schwalbe', 'Albert', false, 'mtb', 'tubeless'),
	item('one', 'tire', 'Schwalbe', 'One', false, 'road', 'clincher'),
	item('g-one', 'tire', 'Schwalbe', 'G-One R', false, 'gravel'),
	item('any-pads', 'pads', 'Generic', 'Sintered disc brake pads', true, null, 'sintered'),
	item('l04c', 'pads', 'Shimano', 'L04C-MF', false, null, 'sintered'),
	item('l05a', 'pads', 'Shimano', 'L05A-RF', false, null, 'organic'),
	item('x2', 'pads', 'Hope', 'X2'),
	item('maven', 'pads', 'SRAM', 'Maven, organic', false, null, 'organic')
];

describe('suggestBrands', () => {
	it('has those that make the kind of part, without "Generic"', () => {
		expect(suggestBrands(items, 'chain', '')).toEqual(['KMC', 'Shimano']);
		expect(suggestBrands(items, 'chain', 'shi')).toEqual(['Shimano']);
		expect(suggestBrands(items, 'chain', 'Homemade')).toEqual([]);
	});
});

describe('suggestModels', () => {
	const labels = (brand: string, query: string) =>
		suggestModels(items, 'chain', brand, query).map(({ label }) => label);

	it('has only those of the brand, however it is written', () => {
		expect(labels('KMC', '')).toEqual(['X9', 'X12']);
		expect(labels(' kmc ', '12')).toEqual(['X12']);
		expect(labels('Homemade', '')).toEqual([]);
	});

	it('has all of them while there is no brand', () => {
		expect(labels('', '')).toEqual(['12-speed chain', 'KMC X9', 'KMC X12', 'Shimano CN-HG701']);
		expect(labels('', '12 km')).toEqual(['KMC X12']);
	});

	it('starts with the tires for the kind of bike, and finds them by it', () => {
		const tires = (query: string, bikeType: components['schemas']['BikeType'] | null) =>
			suggestModels(items, 'tire', 'Schwalbe', query, bikeType).map(
				({ label, note }) => `${label}, ${note ?? ''}`
			);
		expect(tires('', null)).toEqual(['Albert, MTB, tubeless', 'G-One R, Gravel', 'One, Road']);
		expect(tires('', 'gravel')).toEqual(['G-One R, Gravel', 'Albert, MTB, tubeless', 'One, Road']);
		expect(tires('', 'full_suspension')[0]).toBe('Albert, MTB, tubeless');
		expect(tires('road', 'gravel')).toEqual(['One, Road']);
		expect(tires('tubeless', null)).toEqual(['Albert, MTB, tubeless']);
		expect(suggestModels(items, 'tire', '', '', 'road').map(({ id }) => id)).toEqual([
			'any-tire',
			'one',
			'albert',
			'g-one'
		]);
	});

	it('says what brake pads are made of, and finds them by it', () => {
		const pads = (brand: string, query: string) =>
			suggestModels(items, 'pads', brand, query).map(({ label, note }) => [label, note]);
		expect(pads('Shimano', '')).toEqual([
			['L04C-MF', 'Sintered'],
			['L05A-RF', 'Organic']
		]);
		expect(pads('Shimano', 'organic')).toEqual([['L05A-RF', 'Organic']]);
		expect(pads('Hope', '')).toEqual([['X2', undefined]]);
		expect(pads('SRAM', '')).toEqual([['Maven, organic', undefined]]);
	});
});

describe('findItem', () => {
	it('knows a typed model whatever its case and field', () => {
		expect(findItem(items, 'chain', { brand: 'kmc', model: ' x12 ' })?.id).toBe('x12');
		expect(findItem(items, 'chain', { brand: '', model: 'kmc x12' })?.id).toBe('x12');
		expect(findItem(items, 'rear_wheel', { brand: 'dt-swiss', model: 'arc 1400' })?.id).toBe('arc');
		expect(findItem(items, 'cassette', { brand: 'KMC', model: 'X12' })).toBeNull();
		expect(findItem(items, 'chain', { brand: '', model: 'X12' })).toBeNull();
	});
});

describe('makeFields', () => {
	it('takes the spelling of the catalog', () => {
		expect(makeFields(items, 'chain', { brand: '', model: 'kmc x12' })).toEqual({
			brand: 'KMC',
			model: 'X12',
			catalog_item_id: 'x12'
		});
		expect(makeFields(items, 'chain', { brand: 'kmc', model: 'Z1' })).toEqual({
			brand: 'KMC',
			model: 'Z1',
			catalog_item_id: null
		});
	});

	it('keeps what the catalog does not know', () => {
		expect(makeFields(items, 'chain', { brand: ' Homemade ', model: '' })).toEqual({
			brand: 'Homemade',
			model: null,
			catalog_item_id: null
		});
	});

	it('saves no brand for a generic part', () => {
		expect(makeFields(items, 'chain', { brand: '', model: '12-speed chain' })).toEqual({
			brand: null,
			model: '12-speed chain',
			catalog_item_id: 'any'
		});
	});
});

describe('withBrand', () => {
	it('lets go of a model that only another brand makes, not of one typed freely', () => {
		const after = (model: string, brand: string) => withBrand(items, 'chain', model, brand).model;
		expect(after('x12', 'Shimano')).toBe('');
		expect(after('12-speed chain', 'Shimano')).toBe('');
		expect(after('X12', 'KMC')).toBe('X12');
		expect(after('Race 12', 'KMC')).toBe('Race 12');
	});
});
