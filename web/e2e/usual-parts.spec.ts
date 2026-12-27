import { expect, ok, test } from './support/fixtures.ts';
import { pickDay } from './support/pick-day.ts';
import { pick } from './support/remind-me.ts';
import { dayInput, hoursAgo, importRides } from './support/seed.ts';

test('adds the usual parts to a bike from an import', async ({ page, user, isMobile }) => {
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Old', is_default: true } }));
	await importRides(user.api, [{ name: 'Loop', start: hoursAgo(48), minutes: 60, kmh: 24 }]);

	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('link', { name: 'Add the usual parts' }).click();

	// In three steps on a phone, on one page on wide screens.
	const step = async (heading: string) => {
		if (isMobile) {
			await page.getByRole('button', { name: 'Continue' }).click();
			await expect(page.getByRole('heading', { name: heading })).toBeVisible();
		}
	};
	await page.getByText('MTB hardtail').click();
	await step('Check the parts');

	// The parts have done all rides unless they are new.
	await expect(page.getByRole('radio', { name: /The first ride/ })).toBeChecked();
	await page.getByRole('checkbox', { name: /^Headset/ }).uncheck();
	await step('Reminders');
	await pick(page, isMobile, 'Service lower legs every 50 h', 'Fork');
	await pick(page, isMobile, 'Wax every 400 km', 'Chain');
	if (!isMobile) {
		// Under the pointer, the way back loads the bike as it still is.
		await page.getByRole('link', { name: 'Cancel' }).hover();
	}
	await page.getByRole('button', { name: isMobile ? /^Add \d+ parts$/ : 'Add parts' }).click();

	await expect(page.getByText(/^\d+ parts added$/)).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Old' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Add the usual parts' })).toHaveCount(0);

	const parts = ok(await user.api.GET('/v1/components')).items;
	expect(parts.map((p) => p.name)).not.toContain('Headset');
	const total = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(total.bike_type).toBe('hardtail');
	expect(total.usage.distance).toBeGreaterThan(20_000);
	expect(parts.find((p) => p.type === 'chain')?.usage.distance).toBe(total.usage.distance);
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => r.kind).sort()).toEqual(['lower_leg_service', 'wax']);
	// Never serviced: what the parts have ridden counts.
	expect(rules.every((r) => r.status.distance === total.usage.distance)).toBe(true);
});

test('gives parts a day of their own', async ({ page, user, isMobile }) => {
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Old', is_default: true } }));
	await importRides(user.api, [
		{ name: 'Long ago', start: hoursAgo(24 * 60), minutes: 60, kmh: 30 },
		{ name: 'Last week', start: hoursAgo(24 * 7), minutes: 60, kmh: 20 }
	]);
	const day = dayInput(hoursAgo(24 * 30));

	await page.goto(`/bikes/${bike.id}/setup`);
	const next = page.getByRole('button', { name: isMobile ? 'Continue' : 'Add parts' });
	await page.getByText('Gravel').first().click();
	if (isMobile) {
		await next.click();
	}

	const dialog = page.getByRole('dialog');
	const mounted = async (part: string, on: string) => {
		await page.getByRole('button', { name: new RegExp(`^${part}, mounted`) }).click();
		await dialog.getByRole('radio', { name: 'Own day' }).click();
		await pickDay(page, on);
	};
	const done = dialog.getByRole('button', { name: 'Done' });

	await mounted('Chain', day);
	await dialog.getByLabel('Ridden before').fill('lots');
	await expect(dialog.getByText('Enter a distance in km, or leave it empty.')).toBeVisible();
	await done.click();
	await next.click();
	await expect(page.getByText('Check the marked part.')).toBeVisible();
	await page.getByRole('button', { name: /^Chain, mounted/ }).click();
	await dialog.getByLabel('Ridden before').fill('100');
	await expect(dialog.getByText(/^100 km plus all rides since /)).toBeVisible();
	// Enter is "Done" there and does not send the page.
	await page.keyboard.press('Enter');
	await expect(dialog).toHaveCount(0);
	await expect(page.getByText(/parts added$/)).toHaveCount(0);

	// A brake newer than the bike: bleeding it is counted from its own day.
	await mounted('Front brake', day);
	await done.click();

	// What is on the wheel came with it, unless it says otherwise.
	await mounted('Rear wheel', day);
	await done.click();
	await expect(page.getByRole('button', { name: /^Rear tire, mounted: First/ })).toHaveCount(0);
	await mounted('Cassette', dayInput(hoursAgo(24 * 90)));
	await done.click();

	if (isMobile) {
		await next.click();
	}
	// Waxed before last week's ride, which counts for the reminder then.
	await pick(page, isMobile, 'Wax every 400 km', 'Chain', async () => {
		await page.getByRole('button', { name: /^Wax .*, Chain, last service: Never/ }).click();
		const last = page.getByRole('dialog', { name: /^Last service/ });
		await pickDay(page, dayInput(hoursAgo(24 * 14)));
		await last.getByRole('button', { name: 'Done' }).click();
	});
	await pick(page, isMobile, 'Bleed every 1 year', 'Front brake');
	await pick(page, isMobile, 'Bleed every 1 year', 'Rear brake');
	await page.getByRole('button', { name: isMobile ? /^Add \d+ parts$/ : 'Add parts' }).click();
	await expect(page.getByText(/^\d+ parts added$/)).toBeVisible();

	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	const wax = rules.find((r) => r.kind === 'wax');
	expect(wax?.status.last_service_id).toBeTruthy();
	expect(Math.round((wax?.status.distance ?? 0) / 1000)).toBe(20);
	const bleeds = rules
		.filter((r) => r.kind === 'brake_bleed')
		.map((r) => dayInput(new Date(r.status.counted_from)));
	expect(bleeds.sort()).toEqual([dayInput(hoursAgo(24 * 60)), day]);

	const parts = ok(await user.api.GET('/v1/components')).items;
	const km = (name: string) =>
		Math.round((parts.find((p) => p.name === name)?.usage.distance ?? 0) / 1000);
	expect(km('Front tire')).toBe(50);
	expect(km('Chain')).toBe(120);
	expect(km('Rear tire')).toBe(20);
	// Older than the wheel, but on the bike all the time.
	expect(km('Cassette')).toBe(50);
});

test('picks the day with the keyboard, never one to come', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'needs a keyboard');
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Old' } }));
	await page.goto(`/bikes/${bike.id}/setup`);
	const chain = page.getByRole('button', { name: /^Chain, mounted/ });
	await chain.click();
	const dialog = page.getByRole('dialog', { name: /^Chain/ });
	await dialog.getByRole('radio', { name: 'Own day' }).click();
	await dialog.locator('button[aria-current="date"]').focus();
	await expect(dialog.getByRole('button', { name: 'Next month' })).toBeDisabled();
	await page.keyboard.press('ArrowRight');
	await page.keyboard.press('ArrowUp');
	await page.keyboard.press('Enter');
	const week = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' });
	await expect(chain).toContainText(week.format(hoursAgo(24 * 7)));
	await page.keyboard.press('Escape');
	await expect(dialog).toHaveCount(0);
	await expect(chain).toBeFocused();
	await chain.click();
	await dialog.getByRole('button', { name: 'Reset' }).click();
	await expect(dialog.getByRole('radio', { name: 'With the bike' })).toBeChecked();
	await expect(chain).toContainText('Today');
});
