import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import fixture from './setup.fixture.json';
import {
	buildRequest,
	groupParts,
	isAdded,
	keepRules,
	lastServiceProblem,
	mountedDay,
	parseDistance,
	setupParts,
	setupRules,
	startNote,
	startProblem,
	type SetupPart,
	type SetupRule
} from './setup';

// /v1/catalog/builds, /v1/component-types and /v1/service-rule-templates as
// the API answered on 2026-12-21, with the brakes added since.
const builds = fixture.builds as components['schemas']['CatalogBuild'][];
const types = fixture.types as components['schemas']['ComponentTypeEntry'][];
const templates = fixture.templates as components['schemas']['RuleTemplate'][];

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

describe('setupRules', () => {
	it('suggests what fits, nothing ticked: no rules on a rigid fork', () => {
		const rules = setupRules(setupParts(build('gravel')), templates, types, 'metric');
		const keys = rules.map((r) => r.key);
		expect(keys).toContain('brake_front:brake_bleed');
		expect(keys.some((k) => k.startsWith('bike:'))).toBe(false);
		expect(keys).toContain('rear_wheel/tire:tire_sealant');
		expect(keys.some((k) => k.startsWith('fork:'))).toBe(false);
		expect(rules).toHaveLength(12);
		expect(rules.some((r) => r.selected)).toBe(false);
		expect(rules.find((r) => r.key === 'chain:chain_wax')).toMatchObject({
			title: 'Wax every 400 km',
			subject: 'Chain'
		});
		expect(rules.find((r) => r.key === 'brake_rear:brake_bleed')).toMatchObject({
			title: 'Bleed every 1 year',
			subject: 'Rear brake'
		});
	});

	it('services an air fork by moving time', () => {
		const rules = setupRules(setupParts(build('hardtail')), templates, types, 'metric');
		expect(rules.find((r) => r.key === 'fork:fork_lower_leg_service')?.title).toBe(
			'Service lower legs every 50 h'
		);
	});
});

describe('buildRequest', () => {
	it('sends what changed against the build and the ticked rules', () => {
		const parts = setupParts(build('road')).map((p) =>
			p.path === 'rear_wheel' || p.path === 'front_wheel/bearing_left'
				? { ...p, selected: !p.selected }
				: p
		);
		expect(isAdded(find(parts, 'rear_wheel/tire'), parts)).toBe(false);
		const rules = setupRules(parts, templates, types, 'metric').map((r) => ({
			...r,
			selected: r.key !== 'chain:chain_wax'
		}));
		const request = buildRequest('b1', parts, rules, 'metric');
		expect(request.omit).toEqual(['rear_wheel']);
		expect(request.include).toEqual(['front_wheel/bearing_left']);
		expect(request.rules?.some((r) => r.template === 'chain_wax')).toBe(false);
		expect(request.rules?.some((r) => r.part?.startsWith('rear_wheel') === true)).toBe(false);
	});
});

describe('last services', () => {
	const chainWax = (change: Partial<SetupRule> = {}) =>
		setupRules(setupParts(build('gravel')), templates, types, 'metric')
			.filter((r) => r.key === 'chain:chain_wax')
			.map((r) => ({ ...r, selected: true, ...change }));

	it('sends the day, and nothing without one', () => {
		const last = (lastService: string) =>
			buildRequest('b1', [], chainWax({ lastService }), 'metric').rules?.[0]?.last_service_at;
		expect(last('')).toBeNull();
		expect(last('2026-11-02')).toBe(new Date(2026, 10, 2).toISOString());
	});

	it('keeps what was changed when the parts change', () => {
		const changed = chainWax({ selected: false, lastService: '2026-11-02' });
		expect(keepRules(chainWax(), changed)).toEqual(changed);
		expect(keepRules(chainWax(), [])).toEqual(chainWax());
	});

	it('checks the day of ticked reminders only', () => {
		const now = new Date(2026, 11, 25);
		const problems = (change: Partial<SetupRule>) =>
			chainWax({ lastService: '2027-01-01', ...change }).map((r) => lastServiceProblem(r, now));
		expect(problems({})).toEqual(['That day is still to come.']);
		expect(problems({ selected: false })).toEqual([null]);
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

	it('sends only parts that differ and are added', () => {
		const parts = withStarts({
			chain: { mountedOn: '2026-06-01', riddenBefore: '1.200' },
			pads_front: { riddenBefore: '0' },
			pads_rear: { riddenBefore: ' ' },
			headset: { mountedOn: '2026-06-01', selected: false }
		});
		expect(buildRequest('b1', parts, [], 'metric').starts).toEqual([
			{
				path: 'chain',
				mounted_at: new Date(2026, 5, 1).toISOString(),
				initial_distance: 1_200_000
			},
			{ path: 'pads_front', mounted_at: null, initial_distance: 0 }
		]);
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
