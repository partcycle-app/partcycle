import { describe, expect, it } from 'vitest';
import { withOlder } from './paged-list.svelte.js';

describe('withOlder', () => {
	// "e" is the newest; pages of two entries.
	const ids = (first: string, loaded: string): string => {
		const list = (text: string): { id: string }[] => Array.from(text, (id) => ({ id }));
		return withOlder(list(first), list(loaded))
			.map((entry) => entry.id)
			.join('');
	};

	it('adds the older entries that were loaded before', () => {
		expect(ids('ed', '')).toBe('ed');
		expect(ids('ed', 'edcb')).toBe('edcb');
	});

	it('lists an entry once after a newer one was deleted', () => {
		expect(ids('ec', 'edcb')).toBe('ecb');
	});

	it('leaves no gap after a new entry came in', () => {
		expect(ids('ed', 'dcba')).toBe('edcba');
		expect(ids('fe', 'edcb')).toBe('fedcb');
	});

	it('keeps what was loaded when only new entries are on the first page', () => {
		expect(ids('hg', 'edcb')).toBe('hgedcb');
	});

	it('is empty when nothing is left', () => {
		expect(ids('', 'ed')).toBe('');
	});
});
