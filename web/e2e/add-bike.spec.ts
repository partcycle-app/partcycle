import { expect, ok, test } from './support/fixtures.ts';

test('adds a bike from a build with its parts and reminders', async ({ page, user }) => {
	await page.goto('/');
	await expect(page.getByRole('heading', { name: 'Add your first bike' })).toBeVisible();
	await page.getByRole('link', { name: 'Add bike' }).click();

	// Step 1: the kind of bike.
	await expect(page.getByRole('heading', { name: 'What kind of bike?' })).toBeVisible();
	await page.getByText('MTB hardtail').click();
	await page.getByRole('button', { name: 'Continue' }).click();

	// Step 2: name and distance; untick the headset, add one wheel bearing.
	await expect(page.getByRole('heading', { name: 'Check the parts' })).toBeVisible();
	await page.getByRole('button', { name: 'Continue' }).click();
	await expect(page.getByText('Give the bike a name.')).toBeVisible();
	await page.getByLabel('Name').fill('Trail');
	await page.getByLabel('Already ridden').fill('1,200');
	await page.getByRole('checkbox', { name: /^Headset/ }).uncheck();
	await page.getByRole('checkbox', { name: /^Front bearing, left/ }).check();
	await page.getByRole('button', { name: 'Continue' }).click();

	// Step 3: the reminders that fit; only what is ticked is set up.
	await expect(page.getByRole('heading', { name: 'Reminders' })).toBeVisible();
	await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(0);
	await page.getByRole('checkbox', { name: /^Service lower legs every 50 h\s*Fork/ }).check();
	await page.getByRole('checkbox', { name: /^Pad check every 500 km\s*Front/ }).check();
	await page.getByRole('button', { name: /^Add bike with \d+ parts$/ }).click();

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

test('the garage offers to add another bike', async ({ page, user }) => {
	ok(await user.api.POST('/v1/bikes', { body: { name: 'Old' } }));
	await page.goto('/');
	await page.getByRole('link', { name: 'Add bike' }).click();
	await expect(page.getByRole('heading', { name: 'What kind of bike?' })).toBeVisible();
	await page.getByRole('link', { name: 'Garage' }).first().click();
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
});
