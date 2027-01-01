import { describe, expect, it } from 'vitest';
import { lastWaxing, productName, productsInUse } from './products.js';

describe('productName', () => {
	it('names the brand once, and no brand for the stand-in', () => {
		const name = (brand: string, model: string, generic = false) =>
			productName({ brand, model, generic });
		expect(name('Silca', 'Secret Chain Blend')).toBe('Silca Secret Chain Blend');
		expect(name('Molten Speed Wax', 'Molten Speed Wax')).toBe('Molten Speed Wax');
		expect(name('Generic', 'Hot wax', true)).toBe('Hot wax');
	});
});

describe('productsInUse', () => {
	const names = new Map([
		['silca', 'Silca Secret Chain Blend'],
		['any', 'Hot wax'],
		['stans', "Stan's Race Sealant"]
	]);
	const done = (
		kind: 'wax' | 'lube' | 'clean' | 'sealant_refresh' | 'check',
		day: number,
		product_id: string | null = null
	) => ({
		kind,
		performed_at: `2026-12-${String(day)}T10:00:00Z`,
		product_id
	});

	it('is the wax of the latest waxing', () => {
		const services = [done('clean', 22), done('wax', 20, 'silca'), done('wax', 10, 'any')];
		expect(productsInUse(services, names)).toEqual({
			wax: { name: 'Silca Secret Chain Blend', since: new Date('2026-12-20T10:00:00Z') }
		});
	});

	it('is not known without a product, whatever was on it before', () => {
		expect(productsInUse([done('wax', 20), done('wax', 10, 'silca')], names)).toEqual({});
		expect(productsInUse([done('clean', 20)], names)).toEqual({});
	});

	it('is gone once the chain was lubed', () => {
		expect(productsInUse([done('lube', 21), done('wax', 20, 'silca')], names)).toEqual({});
	});

	it('is the sealant of the latest refill', () => {
		const refill = done('sealant_refresh', 12, 'stans');
		expect(productsInUse([done('check', 20), refill], names)).toEqual({
			sealant_refresh: { name: "Stan's Race Sealant", since: new Date('2026-12-12T10:00:00Z') }
		});
		expect(productsInUse([done('sealant_refresh', 20), refill], names)).toEqual({});
	});
});

describe('lastWaxing', () => {
	const catalog = [{ id: 'silca', brand: 'Silca', model: 'Secret Chain Blend', generic: false }];
	const done = (kind: 'wax' | 'lube' | 'clean', day: number, product_id: string | null = null) => ({
		kind,
		performed_at: `2026-12-${String(day)}T10:00:00Z`,
		product_id
	});

	it('is the latest one, with its wax if that is known', () => {
		const at = new Date('2026-12-20T10:00:00Z');
		const services = [done('clean', 22), done('wax', 20, 'silca'), done('wax', 10)];
		expect(lastWaxing(services, catalog)).toEqual({ at, name: 'Silca Secret Chain Blend' });
		expect(lastWaxing([done('wax', 20)], catalog)).toEqual({ at, name: null });
	});

	it('is none on a new chain and after a lube', () => {
		expect(lastWaxing([done('clean', 20)], catalog)).toBeNull();
		expect(lastWaxing([done('lube', 21), done('wax', 20, 'silca')], catalog)).toBeNull();
	});
});
