import { describe, expect, it } from 'vitest';
import { partLabel } from './labels.js';

describe('partLabel', () => {
	it('adds the side for parts that come in pairs', () => {
		expect(partLabel('bearing', 'bearing_right')).toBe('Bearing, right');
		expect(partLabel('pads', 'pads_rear')).toBe('Brake pads, rear');
		expect(partLabel('brake', 'brake_front')).toBe('Brake, front');
		expect(partLabel('chain', 'chain')).toBe('Chain');
	});
});
