import { describe, expect, it } from 'vitest';
import type { components } from '#lib/api/schema.js';
import fixture from './setup.fixture.json';
import { setupParts, type SetupPart } from './setup.js';
import {
	buildRequest,
	keepRules,
	lastServiceProblem,
	ruleTitle,
	setupRule,
	setupRules,
	templatesOf,
	type SetupRule
} from './setup-rules.js';

// /v1/component-types as the API answered on 2026-12-21, with the brakes added
// since, and /v1/service-rule-templates as of 2026-12-27.
const builds = fixture.builds as components['schemas']['CatalogBuild'][];
const types = fixture.types as components['schemas']['ComponentTypeEntry'][];
const templates = fixture.templates as components['schemas']['RuleTemplate'][];

function partsOf(type: components['schemas']['BikeType']): SetupPart[] {
	const build = builds.find((b) => b.bike_type === type);
	if (build === undefined) {
		throw new Error(`no ${type} build`);
	}
	return setupParts(build, []);
}

const suggested = (parts: SetupPart[]) =>
	setupRules(parts, (part) => templatesOf(part?.type ?? 'bike', templates), types, 'metric');
const request = (parts: SetupPart[], rules: SetupRule[]) =>
	buildRequest('b1', parts, rules, templates, [], 'metric');

describe('setupRules', () => {
	it('suggests what fits, nothing ticked: no rules on a rigid fork', () => {
		const rules = suggested(partsOf('gravel'));
		const keys = rules.map((r) => r.key);
		expect(keys).toContain('brake_front:brake_bleed');
		expect(keys).toContain('rear_wheel/tire:sealant_refresh');
		expect(keys.some((k) => k.startsWith('bike:') || k.startsWith('fork:'))).toBe(false);
		expect(rules).toHaveLength(12);
		expect(rules.some((r) => r.selected)).toBe(false);
		expect(rules.find((r) => r.key === 'rear_wheel:hub_service')).toMatchObject({
			subject: 'Rear wheel',
			reminder: { source: 'partcycle' }
		});
	});

	it('names the service and its interval', () => {
		const titles = suggested(partsOf('hardtail')).map((r) => ruleTitle(r, templates, 'metric'));
		expect(titles).toContain('Wax every 300 km');
		expect(titles).toContain('Bleed every 1 year');
		// An air fork is serviced by moving time.
		expect(titles).toContain('Service lower legs every 50 h');
	});
});

describe('buildRequest', () => {
	it('sends what changed against the build and the ticked rules', () => {
		const parts = partsOf('road').map((p) =>
			p.path === 'rear_wheel' || p.path === 'front_wheel/bearing_left'
				? { ...p, selected: !p.selected }
				: p
		);
		const rules = suggested(parts).map((r) => ({ ...r, selected: r.key !== 'chain:wax' }));
		const sent = request(parts, rules);
		expect(sent.omit).toEqual(['rear_wheel']);
		expect(sent.include).toEqual(['front_wheel/bearing_left']);
		expect(sent.rules?.some((r) => r.template === 'chain_wax')).toBe(false);
		expect(sent.rules?.some((r) => r.part?.startsWith('rear_wheel') === true)).toBe(false);
	});

	it('sends whose interval was picked, and one of the rider’s own', () => {
		const parts = partsOf('gravel');
		const part = (path: string) => parts.find((p) => p.path === path) ?? null;
		const rules = [
			setupRule(part('front_wheel'), { kind: 'hub_service', source: 'manufacturer', texts: {} }),
			setupRule(part('chain'), { kind: 'lube', source: 'own', texts: { distance: '150' } })
		].map((rule) => ({ ...rule, selected: true }));
		expect(request(parts, rules).rules).toEqual([
			{
				part: 'front_wheel',
				template: 'front_wheel_hub_service',
				interval_source: 'manufacturer',
				last_service_at: null
			},
			expect.objectContaining({ part: 'chain', kind: 'lube', interval_distance: 150_000 })
		]);
	});

	it('sends only starts that differ, of parts that are added', () => {
		const starts: Record<string, Partial<SetupPart>> = {
			chain: { mountedOn: '2026-06-01', riddenBefore: '1.200' },
			pads_front: { riddenBefore: '0' },
			pads_rear: { riddenBefore: ' ' },
			headset: { mountedOn: '2026-06-01', selected: false }
		};
		const parts = partsOf('gravel').map((p) => ({ ...p, ...starts[p.path] }));
		expect(request(parts, []).starts).toEqual([
			{
				path: 'chain',
				mounted_at: new Date(2026, 5, 1).toISOString(),
				initial_distance: 1_200_000
			},
			{ path: 'pads_front', mounted_at: null, initial_distance: 0 }
		]);
	});
});

describe('last services', () => {
	const chainWax = (change: Partial<SetupRule> = {}) =>
		suggested(partsOf('gravel'))
			.filter((r) => r.key === 'chain:wax')
			.map((r) => ({ ...r, selected: true, ...change }));

	it('sends the day, and nothing without one', () => {
		const last = (lastService: string) =>
			request(partsOf('gravel'), chainWax({ lastService })).rules?.[0]?.last_service_at;
		expect(last('')).toBeNull();
		expect(last('2026-11-02')).toBe(new Date(2026, 10, 2).toISOString());
	});

	it('keeps what was changed when the parts change', () => {
		const parts = partsOf('gravel');
		const changed = chainWax({ selected: false, lastService: '2026-11-02' });
		expect(keepRules(chainWax(), changed, parts, types)).toEqual(changed);
		expect(keepRules(chainWax(), [], parts, types)).toEqual(chainWax());
	});

	it('checks the day of ticked reminders only', () => {
		const now = new Date(2026, 11, 25);
		const problems = (change: Partial<SetupRule>) =>
			chainWax({ lastService: '2027-01-01', ...change }).map((r) => lastServiceProblem(r, now));
		expect(problems({})).toEqual(['That day is still to come.']);
		expect(problems({ selected: false })).toEqual([null]);
	});
});
