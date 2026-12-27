import { describe, expect, it } from 'vitest';
import { readThemeChoice, resolveTheme } from './theme.js';

describe('theme', () => {
	it('reads a stored choice and falls back to system', () => {
		expect(readThemeChoice({ getItem: () => 'dark' })).toBe('dark');
		expect(readThemeChoice({ getItem: () => 'light' })).toBe('light');
		expect(readThemeChoice({ getItem: () => null })).toBe('system');
		expect(readThemeChoice({ getItem: () => 'sepia' })).toBe('system');
	});

	it('follows the device only for system', () => {
		expect(resolveTheme('system', true)).toBe('dark');
		expect(resolveTheme('system', false)).toBe('light');
		expect(resolveTheme('light', true)).toBe('light');
		expect(resolveTheme('dark', false)).toBe('dark');
	});
});
