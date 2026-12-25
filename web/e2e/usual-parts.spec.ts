import { expect, ok, test } from './support/fixtures.ts';
import { hoursAgo, importRides } from './support/seed.ts';

test('adds the usual parts to a bike from an import', async ({ page, user }) => {
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Old', is_default: true } }));
	await importRides(user.api, [{ name: 'Loop', start: hoursAgo(48), minutes: 60, kmh: 24 }]);

	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('link', { name: 'Add the usual parts' }).click();

	await expect(page.getByRole('heading', { name: 'What kind of bike?' })).toBeVisible();
	await page.getByText('MTB hardtail').click();
	await page.getByRole('button', { name: 'Continue' }).click();

	// The parts have done all rides unless they are new.
	await expect(page.getByRole('heading', { name: 'Check the parts' })).toBeVisible();
	await expect(page.getByRole('radio', { name: /The first ride/ })).toBeChecked();
	await page.getByRole('checkbox', { name: /^Headset/ }).uncheck();
	await page.getByRole('button', { name: 'Continue' }).click();

	await expect(page.getByRole('heading', { name: 'Reminders' })).toBeVisible();
	await page.getByRole('checkbox', { name: /^Wax every 400 km\s*Chain/ }).uncheck();
	await page.getByRole('button', { name: /^Add \d+ parts$/ }).click();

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
	expect(rules.length).toBeGreaterThan(5);
	expect(rules.some((r) => r.kind === 'wax')).toBe(false);
	expect(rules.every((r) => r.status.distance === 0)).toBe(true);
});
