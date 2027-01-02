import { describe, expect, it } from 'vitest';
import { beforeText, waxedText } from './chain-condition.js';

describe('waxedText', () => {
	const now = new Date(2026, 11, 29);
	const text = (name: string | null, distance: number | null): string => {
		const waxed = { at: new Date(2026, 11, 12), name };
		const { lead, name: shown, end } = waxedText({ waxed, distance }, 'metric', now);
		return [lead, shown + end].filter(Boolean).join(' ');
	};

	it('says how far the last wax got', () => {
		expect(text('Hot wax', 490_000)).toBe('After 490 km on Hot wax');
		expect(text(null, 490_000)).toBe('After 490 km on the last wax');
	});

	it('says since when it was on without the distance', () => {
		expect(text('Hot wax', null)).toBe('On Hot wax, since Dec 12');
		expect(text(null, null)).toBe('On the last wax, since Dec 12');
	});
});

describe('beforeText', () => {
	it('joins what was said', () => {
		expect(beforeText('getting_dry', true)).toBe('getting dry, wet');
		expect(beforeText('noisy', false)).toBe('noisy');
		expect(beforeText(null, true)).toBe('wet');
		expect(beforeText(null, false)).toBeNull();
	});
});
