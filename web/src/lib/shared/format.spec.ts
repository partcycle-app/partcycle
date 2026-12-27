import { describe, expect, it } from 'vitest';
import { formatBytes, formatDays, parseDistance } from './format.js';

describe('formatDays', () => {
	it('uses the largest even unit', () => {
		expect(formatDays(365)).toBe('1 year');
		expect(formatDays(14)).toBe('2 weeks');
		expect(formatDays(10)).toBe('10 days');
	});
});

describe('parseDistance', () => {
	it('reads the rider’s unit', () => {
		expect(parseDistance('4,200', 'metric')).toBe(4_200_000);
		expect(parseDistance('', 'metric')).toBe(0);
		expect(parseDistance('10', 'imperial')).toBe(16_093);
		expect(parseDistance('-1', 'metric')).toBeNull();
		expect(parseDistance('abc', 'metric')).toBeNull();
	});

	it.each([
		['12,5', 12.5],
		['12.5', 12.5],
		['1.200', 1200],
		['1,200', 1200],
		['1 200', 1200],
		['1.200,5', 1200.5],
		['1,200.5', 1200.5],
		['12,345,678', 12_345_678],
		['1200,75', 1200.75],
		['0.500', 0.5],
		['0,5', 0.5],
		[',5', 0.5],
		['5,', 5]
	])('reads "%s" as %d km', (typed, km) => {
		expect(parseDistance(typed, 'metric')).toBe(Math.round(km * 1000));
	});

	it.each(['1,2,3', '1.200.5', '1,20,300', '.', '1e3', '12 km'])('refuses "%s"', (typed) => {
		expect(parseDistance(typed, 'metric')).toBeNull();
	});
});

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
