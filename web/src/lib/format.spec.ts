import { describe, expect, it } from 'vitest';
import { formatBytes } from './format';

describe('formatBytes', () => {
	it.each([
		[1024 ** 3, '1 GB'],
		[4 * 1024 ** 3, '4 GB'],
		// Never more than allowed.
		[1.99 * 1024 ** 3, '1.9 GB'],
		[500 * 1024 ** 2, '500 MB']
	])('%d bytes: %s', (bytes, text) => {
		expect(formatBytes(bytes)).toBe(text);
	});
});
