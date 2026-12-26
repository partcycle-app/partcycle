import { expect, ok, test } from './support/fixtures.ts';

test('adds a bike from a build with its parts and reminders', async ({ page, user, isMobile }) => {
	await page.goto('/');
	await expect(page.getByRole('heading', { name: 'Add your first bike' })).toBeVisible();
	await page.getByRole('link', { name: 'Add bike' }).click();

	// In three steps on a phone, on one page on wide screens.
	const next = page.getByRole('button', { name: isMobile ? 'Continue' : 'Add bike' });
	const heading = (name: string) => page.getByRole('heading', { name });

	// Step 1: the kind of bike.
	await expect(heading(isMobile ? 'What kind of bike?' : 'Add bike')).toBeVisible();
	await page.getByText('MTB hardtail').click();
	if (isMobile) {
		await next.click();
		await expect(heading('Check the parts')).toBeVisible();
	}

	// Step 2: name and distance; untick the headset, add one wheel bearing.
	await next.click();
	await expect(page.getByText('Give the bike a name.')).toBeVisible();
	await page.getByLabel('Name').fill('Trail');
	await page.getByLabel('Already ridden').fill('1,200');
	await page.getByRole('checkbox', { name: /^Headset/ }).uncheck();
	await page.getByRole('checkbox', { name: /^Front bearing, left/ }).check();

	// Step 3: the reminders that fit; only what is ticked is set up.
	if (isMobile) {
		await next.click();
		await expect(heading('Reminders')).toBeVisible();
	}
	await expect(page.getByRole('checkbox', { name: / every /, checked: true })).toHaveCount(0);
	await page.getByRole('checkbox', { name: /^Service lower legs every 50 h\s*Fork/ }).check();
	await page.getByRole('checkbox', { name: /^Pad check every 500 km\s*Front/ }).check();
	await page.getByRole('button', { name: /^Add bike/ }).click();

	await expect(page.getByRole('heading', { name: 'Trail' })).toBeVisible();
	await expect(page.getByText('Trail added')).toBeVisible();

	const bikes = ok(await user.api.GET('/v1/bikes')).items;
	expect(bikes).toHaveLength(1);
	expect(bikes[0]).toMatchObject({
		name: 'Trail',
		bike_type: 'hardtail',
		is_default: true,
		initial_distance: 1_200_000
	});
	const parts = ok(await user.api.GET('/v1/components')).items;
	const names = parts.map((p) => p.name);
	expect(names).toContain('Front bearing, left');
	expect(names).not.toContain('Headset');
	expect(names).not.toContain('Rear bearing, left');
	expect(parts.find((p) => p.type === 'chain')?.usage.distance).toBe(1_200_000);
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => r.kind).sort()).toEqual(['lower_leg_service', 'pad_check']);
	// Never serviced, so a rule shorter than what the bike has ridden is due.
	const pads = rules.find((r) => r.kind === 'pad_check');
	expect(pads?.status).toMatchObject({ distance: 1_200_000, due: true });
});

test('the garage offers to add another bike', async ({ page, user, isMobile }) => {
	ok(await user.api.POST('/v1/bikes', { body: { name: 'Old' } }));
	await page.goto('/');
	await page.getByRole('link', { name: 'Add bike' }).click();
	await expect(
		page.getByRole('heading', { name: isMobile ? 'What kind of bike?' : 'Add bike' })
	).toBeVisible();
	await page.getByRole('link', { name: 'Garage' }).first().click();
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
});

test('keeps what was picked on the one page of wide screens', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'Phones have steps.');
	await page.goto('/bikes/new');
	const pane = page.getByRole('complementary', { name: 'Your bike' });
	const wax = page.getByRole('checkbox', { name: /^Wax every 400 km\s*Chain/ });
	const chain = page.getByRole('checkbox', { name: 'Chain', exact: true });
	const reminders = (count: number) =>
		expect(pane.getByRole('definition').nth(1)).toHaveText(String(count));

	await wax.check();
	await reminders(1);
	// A part that is not there has no reminder; with the part it is back.
	await chain.uncheck();
	await expect(wax).toHaveCount(0);
	await reminders(0);
	await chain.check();
	await expect(wax).toBeChecked();
	// So it is after a look at another kind of bike.
	await page.getByRole('checkbox', { name: 'Headset' }).uncheck();
	await page.getByText('MTB hardtail').click();
	await expect(page.getByRole('checkbox', { name: 'Headset' })).toBeChecked();
	await page.getByText('Gravel').first().click();
	await expect(page.getByRole('checkbox', { name: 'Headset' })).not.toBeChecked();
	await expect(wax).toBeChecked();

	await page.getByRole('button', { name: 'Select all reminders' }).click();
	await page.getByRole('button', { name: 'Clear all reminders' }).click();
	await reminders(0);

	await page.getByLabel('Name').fill('Commuter');
	await page.keyboard.press('Control+Enter');
	await expect(page.getByText('Commuter added')).toBeVisible();
	const parts = ok(await user.api.GET('/v1/components')).items;
	expect(parts.map((p) => p.name)).not.toContain('Headset');
	expect(ok(await user.api.GET('/v1/service-rules')).items).toHaveLength(0);
});
