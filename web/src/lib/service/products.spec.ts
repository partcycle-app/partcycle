import { describe, expect, it } from 'vitest';
import { productName, waxOnChain } from './products.js';

describe('productName', () => {
	it('names the brand once, and no brand for the stand-in', () => {
		const name = (brand: string, model: string, generic = false) =>
			productName({ brand, model, generic });
		expect(name('Silca', 'Secret Chain Blend')).toBe('Silca Secret Chain Blend');
		expect(name('Molten Speed Wax', 'Molten Speed Wax')).toBe('Molten Speed Wax');
		expect(name('Generic', 'Hot wax', true)).toBe('Hot wax');
	});
});

describe('waxOnChain', () => {
	const names = new Map([
		['silca', 'Silca Secret Chain Blend'],
		['any', 'Hot wax']
	]);
	const done = (kind: 'wax' | 'lube' | 'clean', day: number, product_id: string | null = null) => ({
		kind,
		performed_at: `2026-12-${String(day)}T10:00:00Z`,
		product_id
	});

	it('is the wax of the latest waxing', () => {
		const services = [done('clean', 22), done('wax', 20, 'silca'), done('wax', 10, 'any')];
		expect(waxOnChain(services, names)).toEqual({
			name: 'Silca Secret Chain Blend',
			since: new Date('2026-12-20T10:00:00Z')
		});
	});

	it('is not known without a product, whatever was on it before', () => {
		expect(waxOnChain([done('wax', 20), done('wax', 10, 'silca')], names)).toBeNull();
		expect(waxOnChain([done('clean', 20)], names)).toBeNull();
	});

	it('is gone once the chain was lubed', () => {
		expect(waxOnChain([done('lube', 21), done('wax', 20, 'silca')], names)).toBeNull();
	});
});
