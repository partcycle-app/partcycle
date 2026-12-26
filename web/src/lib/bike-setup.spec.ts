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
		const sealant = setup.rules.find((r) => r.key === 'rear_wheel/tire:tire_sealant');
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
});
