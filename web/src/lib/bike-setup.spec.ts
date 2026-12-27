import { describe, expect, it } from 'vitest';
import type { SetupCatalog } from './bike-setup.svelte';
import { BikeSetup } from './bike-setup.svelte';
import fixture from './setup.fixture.json';

const catalog = fixture as unknown as SetupCatalog;
const id = (type: string) => catalog.builds.find((b) => b.bike_type === type)?.id ?? '';

describe('BikeSetup', () => {
	it('offers reminders only for parts that are added, and remembers them', () => {
		const setup = new BikeSetup(catalog, 'metric', id('gravel'));
		const wheel = setup.parts.find((p) => p.path === 'rear_wheel');
		const sealant = setup.rules.find((r) => r.key === 'rear_wheel/tire:sealant_refresh');
		if (wheel === undefined || sealant === undefined) {
			throw new Error('no wheel or sealant');
		}
		sealant.selected = true;
		expect(setup.ticked).toBe(1);
		wheel.selected = false;
		expect(setup.ticked).toBe(0);
		expect(setup.request().rules).toEqual([]);
		wheel.selected = true;
		expect(setup.request().rules).toMatchObject([
			{ part: 'rear_wheel/tire', template: 'tire_sealant' }
		]);
	});

	it('keeps what was changed when another kind of bike was looked at', () => {
		const setup = new BikeSetup(catalog, 'metric', id('hardtail'));
		const fork = setup.rules.find((r) => r.part === 'fork');
		const headset = setup.parts.find((p) => p.path === 'headset');
		if (fork === undefined || headset === undefined) {
			throw new Error('no fork or headset');
		}
		fork.selected = true;
		headset.selected = false;
		setup.choose(id('gravel'));
		// A rigid fork has nothing to service.
		expect(setup.rules.some((r) => r.part === 'fork')).toBe(false);
		expect(setup.request().omit).toEqual([]);
		setup.choose(id('hardtail'));
		expect(setup.request()).toMatchObject({ omit: ['headset'], rules: [{ part: 'fork' }] });
	});

	function gravel() {
		const setup = new BikeSetup(catalog, 'metric', id('gravel'));
		const part = (path: string) => {
			const found = setup.parts.find((p) => p.path === path);
			if (found === undefined) {
				throw new Error(`no ${path}`);
			}
			return found;
		};
		const ticked = () => setup.rules.filter((r) => r.selected).map((r) => r.key);
		return { setup, part, ticked };
	}

	it('takes a reminder of the rider’s own, also after a look at another bike', () => {
		const { setup, part, ticked } = gravel();
		const own = { kind: 'replace', source: 'own', texts: { distance: '10000' } } as const;
		setup.remind(part('bottom_bracket'), own, null);
		expect(ticked()).toEqual(['bottom_bracket:replace']);
		expect(setup.kindsFor(part('bottom_bracket'))).not.toContain('replace');
		setup.choose(id('hardtail'));
		setup.choose(id('gravel'));
		expect(setup.request().rules).toMatchObject([
			{ part: 'bottom_bracket', kind: 'replace', interval_distance: 10_000_000 }
		]);
	});

	it('changes a reminder, also into another service', () => {
		const { setup, part, ticked } = gravel();
		const chain = part('chain');
		const [wax] = setup.rulesOf(chain);
		if (wax === undefined) {
			throw new Error('no wax');
		}
		setup.tick(wax, true);
		setup.remind(chain, { kind: 'wax', source: 'own', texts: { distance: '300' } }, wax);
		expect(setup.rulesOf(chain).map((r) => setup.titleOf(r))).toEqual(['Wax every 300 km']);
		expect(setup.kindsFor(chain)).not.toContain('lube');
		expect(setup.kindsFor(chain, wax)).toContain('lube');
		setup.remind(chain, { kind: 'lube', source: 'own', texts: { distance: '150' } }, wax);
		expect(ticked()).toEqual(['chain:lube']);
	});

	it('never ticks both wax and lube', () => {
		const { setup, part, ticked } = gravel();
		setup.remind(part('chain'), { kind: 'lube', source: 'own', texts: { distance: '150' } }, null);
		setup.tickUsual();
		expect(setup.usualTicked).toBe(true);
		expect(ticked()).toContain('chain:lube');
		expect(ticked()).not.toContain('chain:wax');
		const wax = setup.rules.find((r) => r.key === 'chain:wax');
		if (wax !== undefined) {
			setup.tick(wax, true);
		}
		expect(ticked()).toContain('chain:wax');
		expect(ticked()).not.toContain('chain:lube');
		setup.untickAll();
		expect(setup.ticked).toBe(0);
	});

	it('lists all services of a part, the usual ones first', () => {
		const { setup, part, ticked } = gravel();
		const services = () =>
			setup.servicesOf(part('chain')).map(({ kind, usual, rule }) => [kind, usual, rule !== null]);
		expect(services()[0]).toEqual(['wax', true, true]);
		expect(services()).toContainEqual(['lube', false, false]);
		setup.remind(part('chain'), { kind: 'lube', source: 'own', texts: { distance: '150' } }, null);
		expect(services()[0]).toEqual(['wax', true, true]);
		expect(services()).toContainEqual(['lube', false, true]);
		expect(setup.servicesOf(part('bottom_bracket')).some((s) => s.usual)).toBe(false);
		// Those of the rider's own are not among the usual ones.
		setup.untickAll();
		setup.tickUsual();
		expect(ticked()).toContain('chain:wax');
		expect(ticked()).not.toContain('chain:lube');
	});
});
