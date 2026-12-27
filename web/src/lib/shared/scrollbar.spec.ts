import { describe, expect, it } from 'vitest';
import { scrollTopAt, thumbOf } from './scrollbar.js';

describe('thumbOf', () => {
	it('is not there when everything fits', () => {
		expect(thumbOf({ view: 800, content: 800, top: 0 })).toBeNull();
		expect(thumbOf({ view: 800, content: 801, top: 0 })).toBeNull();
	});

	it('is as long as the visible share and reaches both ends', () => {
		expect(thumbOf({ view: 808, content: 1616, top: 0 })).toEqual({ size: 400, offset: 4 });
		expect(thumbOf({ view: 808, content: 1616, top: 808 })).toEqual({ size: 400, offset: 404 });
	});

	it('stays large enough to grab', () => {
		expect(thumbOf({ view: 808, content: 200_000, top: 0 })?.size).toBe(36);
	});

	it('stays inside when the page bounces past its end', () => {
		expect(thumbOf({ view: 808, content: 1616, top: -50 })?.offset).toBe(4);
		expect(thumbOf({ view: 808, content: 1616, top: 900 })?.offset).toBe(404);
	});
});

describe('scrollTopAt', () => {
	it('is the reverse of the thumb position', () => {
		const area = { view: 700, content: 5000, top: 1234 };
		const thumb = thumbOf(area);
		expect(scrollTopAt(thumb?.offset ?? 0, area)).toBeCloseTo(1234);
	});

	it('stops at both ends', () => {
		const area = { view: 808, content: 1616, top: 0 };
		expect(scrollTopAt(-100, area)).toBe(0);
		expect(scrollTopAt(9000, area)).toBe(808);
	});
});
