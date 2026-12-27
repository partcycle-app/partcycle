import { describe, expect, it, vi } from 'vitest';
import { follow, stepsBack, type Trail } from './way-back.js';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

const at = (path: string): string => `https://app.test${path}`;
const trail = (...paths: string[]): Trail => ({ urls: paths.map(at), at: paths.length - 1 });

describe('stepsBack', () => {
	it('leads to the page before', () => {
		expect(stepsBack(trail('/', '/bikes/1/log', '/parts/2'))).toBe(1);
	});

	it('has nowhere to go from a page opened directly', () => {
		expect(stepsBack(trail('/parts/2'))).toBe(0);
		expect(stepsBack({ urls: [], at: 0 })).toBe(0);
	});

	it('ignores what was opened on the page itself, and what lies ahead', () => {
		expect(stepsBack(trail('/rides', '/parts/new', '/parts/new'))).toBe(2);
		expect(stepsBack({ urls: ['/rides', '/rides/1', '/parts/2'].map(at), at: 1 })).toBe(1);
	});

	it('tells pages apart by their query', () => {
		expect(stepsBack(trail('/parts', '/parts/new', '/parts/new?kind=chain'))).toBe(1);
	});

	it('skips the pages of what is left', () => {
		const tabs = trail('/rides/7', '/bikes/1', '/bikes/1/log', '/bikes/1/rides');
		expect(stepsBack(tabs, '/bikes/1')).toBe(3);
		expect(stepsBack(trail('/bikes/12', '/bikes/1'), '/bikes/1')).toBe(1);
		expect(stepsBack(trail('/bikes/1', '/bikes/1/log'), '/bikes/1')).toBe(0);
	});
});

describe('follow', () => {
	const go = (from: Trail, type: 'link' | 'goto' | 'popstate', path: string, delta = 0): Trail =>
		follow(from, { type, delta, url: at(path) });

	it('adds links, and drops what lay ahead', () => {
		const back = go(go(trail('/'), 'link', '/rides'), 'popstate', '/', -1);
		expect(back).toEqual({ urls: ['/', '/rides'].map(at), at: 0 });
		expect(go(back, 'link', '/parts')).toEqual(trail('/', '/parts'));
	});

	it('replaces the current page for anything that may have replaced it', () => {
		expect(go(trail('/', '/bikes/new'), 'goto', '/bikes/1')).toEqual(trail('/', '/bikes/1'));
	});

	it('starts over once it lost track', () => {
		expect(go(trail('/rides'), 'popstate', '/parts', -1)).toEqual(trail('/parts'));
		expect(go(trail('/', '/rides'), 'popstate', '/parts', -1)).toEqual(trail('/parts'));
	});
});
