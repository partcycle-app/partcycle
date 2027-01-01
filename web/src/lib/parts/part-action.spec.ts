import { describe, expect, it } from 'vitest';
import { addFormOf } from './part-action.js';

const form = (query: string) => addFormOf(new URLSearchParams(query));

describe('addFormOf', () => {
	it('is only about adding a part', () => {
		expect(form('part=1')).toBeNull();
		expect(form('add')).toMatchObject({
			type: null,
			place: null,
			fresh: false,
			make: { brand: '', model: '' }
		});
	});

	it('keeps the kind, the model and the spot', () => {
		expect(form('add&type=chain&brand=KMC&model=X12&parent=b1&slot=chain&fresh')).toMatchObject({
			type: 'chain',
			make: { brand: 'KMC', model: 'X12' },
			place: 'b1:chain',
			fresh: true
		});
	});

	it('leaves the spot open while the kind is not known', () => {
		expect(form('add&type=nonsense&parent=b1&slot=chain')).toMatchObject({
			type: null,
			place: null
		});
	});
});
