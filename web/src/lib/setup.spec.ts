import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import fixture from './setup.fixture.json';
import {
	groupParts,
	mountedDay,
	parseDistance,
	setupParts,
	startNote,
	startProblem,
	type SetupPart
} from './setup';

// /v1/catalog/builds as the API answered on 2026-12-21, with the brakes added since.
const builds = fixture.builds as components['schemas']['CatalogBuild'][];

function build(type: components['schemas']['BikeType']) {
	const found = builds.find((b) => b.bike_type === type);
	if (found === undefined) {
		throw new Error(`no ${type} build`);
	}
	return found;
}

function find(parts: SetupPart[], path: string): SetupPart {
	const part = parts.find((p) => p.path === path);
	if (part === undefined) {
		throw new Error(`no ${path}`);
	}
	return part;
}

describe('setupParts', () => {
	it('puts wheel parts in their wheel’s group and leaves bearings unticked', () => {
		const parts = setupParts(build('gravel'));
		expect(find(parts, 'front_wheel/tire')).toMatchObject({
			parent: 'front_wheel',
			group: 'front_wheel',
			name: 'Front tire',
			selected: true
		});
		expect(find(parts, 'fork')).toMatchObject({ group: 'suspension', subtype: 'rigid' });
		expect(find(parts, 'rear_wheel/cassette')).toMatchObject({
			parent: 'rear_wheel',
			group: 'drivetrain'
		});
		expect(find(parts, 'rear_wheel/bearing_left')).toMatchObject({
			group: 'rear_wheel',
			optional: true,
			selected: false
		});
	});

	it('groups parts in the part tree’s order', () => {
		const groups = groupParts(setupParts(build('full_suspension')));
		expect(groups.map((g) => g.key)).toEqual([
			'drivetrain',
			'rear_wheel',
			'front_wheel',
			'brakes',
			'suspension',
			'cockpit'
		]);
		expect(groups[4]?.parts.map((p) => p.name)).toEqual(['Fork', 'Rear shock']);
	});
});

describe('when parts were mounted', () => {
	function withStarts(starts: Record<string, Partial<SetupPart>>): SetupPart[] {
		return setupParts(build('gravel')).map((p) => ({ ...p, ...starts[p.path] }));
	}

	it('starts parts with the wheel they are on unless they have their own day', () => {
		const parts = withStarts({
			rear_wheel: { mountedOn: '2026-06-01' },
			'rear_wheel/cassette': { mountedOn: '2025-01-10' },
			'rear_wheel/rotor': { mountedOn: '2026-08-01' }
		});
		expect(mountedDay(find(parts, 'chain'), parts)).toBe('');
		expect(mountedDay(find(parts, 'rear_wheel/tire'), parts)).toBe('2026-06-01');
		expect(mountedDay(find(parts, 'rear_wheel/cassette'), parts)).toBe('2025-01-10');
	});

	it('says what counts', () => {
		const now = new Date(2026, 11, 25);
		const usual = { label: 'First ride', note: 'All rides count.', rides: 'all rides of the bike' };
		const note = (path: string, starts: Record<string, Partial<SetupPart>>) => {
			const parts = withStarts(starts);
			return startNote(find(parts, path), parts, usual, 'metric', now);
		};
		const wheel = { rear_wheel: { mountedOn: '2026-06-01' } };
		expect(note('chain', {})).toBe('All rides count.');
		expect(note('chain', { chain: { riddenBefore: '1200' } })).toBe(
			'1,200 km plus all rides of the bike.'
		);
		expect(note('rear_wheel/tire', wheel)).toBe('All rides since Jun 1 count.');
		expect(note('rear_wheel/tire', { ...wheel, 'rear_wheel/tire': { riddenBefore: '50' } })).toBe(
			'50 km plus all rides since Jun 1.'
		);
	});

	it('says what is wrong', () => {
		const now = new Date(2026, 11, 25);
		const chain = (start: Partial<SetupPart>) => find(withStarts({ chain: start }), 'chain');
		expect(startProblem(chain({}), 'metric', now)).toBeNull();
		expect(startProblem(chain({ mountedOn: '2027-01-01' }), 'metric', now)?.field).toBe('day');
		expect(startProblem(chain({ riddenBefore: 'lots' }), 'metric', now)?.field).toBe('ridden');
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
