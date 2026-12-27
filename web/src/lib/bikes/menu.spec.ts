import { describe, expect, it } from 'vitest';
import { attention, initials, readMenuOpen } from './menu.js';

describe('initials', () => {
	it('takes the first letters of two words, or two letters of one', () => {
		expect(initials('Canyon Grizl CF')).toBe('CG');
		expect(initials('Gravel')).toBe('Gr');
		expect(initials(' X ')).toBe('X');
		expect(initials('🚲 Winter')).toBe('🚲W');
	});
});

describe('attention', () => {
	it('names only what needs attention', () => {
		expect(attention({ due: 1, soon: 2 })).toBe('1 due, 2 soon');
		expect(attention({ due: 0, soon: 1 })).toBe('1 soon');
		expect(attention({ due: 0, soon: 0 })).toBe('');
	});
});

describe('readMenuOpen', () => {
	it('is open until it was closed', () => {
		expect(readMenuOpen({ getItem: () => null })).toBe(true);
		expect(readMenuOpen({ getItem: () => 'open' })).toBe(true);
		expect(readMenuOpen({ getItem: () => 'closed' })).toBe(false);
	});
});
