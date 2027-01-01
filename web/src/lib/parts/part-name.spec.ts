import { describe, expect, it } from 'vitest';
import { genericNames, givenName, usualName } from './part-name.js';

const part = (type: 'tire' | 'chain' | 'rotor', name: string) => ({
	path: name,
	type,
	subtype: null,
	catalog_item_id: null,
	name,
	optional: false
});
const builds = [{ parts: [part('tire', 'Front tire'), part('tire', 'Rear tire')] }];
const generic = genericNames({ type: 'tire', subtype: null }, builds);

describe('genericNames', () => {
	it('has the names of the kind, the type and the setup of a bike', () => {
		expect(generic).toEqual(['Tire', 'Front tire', 'Rear tire']);
		expect(genericNames({ type: 'fork', subtype: 'rigid' }, builds)).toEqual([
			'Rigid fork',
			'Fork'
		]);
	});
});

describe('givenName', () => {
	it('is empty for a generic name and for brand and model', () => {
		const made = { brand: 'Schwalbe', model: 'G-One' };
		expect(givenName({ name: 'Front tire', ...made }, generic)).toBe('');
		expect(givenName({ name: 'Schwalbe G-One', ...made }, generic)).toBe('');
		expect(givenName({ name: 'Winter tire', ...made }, generic)).toBe('Winter tire');
		expect(givenName({ name: 'Winter tire', brand: null, model: null }, generic)).toBe(
			'Winter tire'
		);
	});
});

describe('usualName', () => {
	it('is brand and model, else a generic name', () => {
		expect(usualName(' Schwalbe G-One ', 'Front tire', generic)).toBe('Schwalbe G-One');
		expect(usualName('', 'Front tire', generic)).toBe('Front tire');
		expect(usualName('', 'Schwalbe G-One', generic)).toBe('Tire');
	});
});
