import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

/** A ride already here and an import that overlaps it by half. */
async function conflict(api: Parameters<typeof bikeWithChain>[0]) {
	const { bike } = await bikeWithChain(api);
	await importRides(api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const report = await importRides(api, [
		{ name: 'Long version', start: hoursAgo(5.5), minutes: 60, kmh: 30 }
	]);
	expect(report.conflicts).toBe(1);
	return bike;
}

test('resolves an overlap by tapping the ride to keep', async ({ page, user, isMobile }) => {
	await conflict(user.api);

	if (isMobile) {
		// The garage banner leads here; wide screens settle it in the garage.
		await page.goto('/');
		await page.getByRole('link', { name: 'Same ride twice, pick one' }).click();
	} else {
		await page.goto('/rides');
	}
	const toResolve = page.getByRole('region', { name: /To resolve/ });
	await expect(toResolve).toContainText('These rides overlap in time.');

	// Undo keeps the conflict.
	await toResolve.getByRole('button', { name: /Morning loop/ }).click();
	await expect(toResolve).toBeHidden();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(toResolve).toBeVisible();

	// Keep the new ride; the step runs once the toast is gone.
	await toResolve.getByRole('button', { name: /Long version/ }).click();
	await expect(page.getByText('Kept Long version')).toBeVisible();
	await expect(page.getByText('Kept Long version')).toBeHidden({ timeout: 10_000 });
	await expect
		.poll(async () => ok(await user.api.GET('/v1/activity-conflicts')).items.length)
		.toBe(0);
	const rides = ok(await user.api.GET('/v1/activities')).items;
	expect(rides.map((r) => r.name)).toEqual(['Long version']);
	await expect(page.getByRole('link', { name: /Long version/ })).toBeVisible();
	await expect(page.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);
});

test('moves a ride to another bike and deletes it', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const other = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	await importRides(user.api, [{ name: 'Evening spin', start: hoursAgo(3), minutes: 30, kmh: 24 }]);

	await page.goto('/rides');
	await expect(page.getByRole('link', { name: /Evening spin/ })).toContainText(bike.name);
	await page.getByRole('link', { name: /Evening spin/ }).click();
	await expect(page.getByRole('heading', { name: 'Evening spin' })).toBeVisible();
	await expect(page.getByText('From GPX upload')).toBeVisible();

	await page.getByRole('button', { name: 'Change' }).click();
	await page.getByLabel('Bike for this ride').selectOption(other.id);
	await expect(page.getByText('Moved to Commuter')).toBeVisible();
	await expect(page.getByRole('region', { name: 'Bike' })).toContainText('Commuter');
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(page.getByRole('region', { name: 'Bike' })).toContainText(bike.name);

	await page.getByRole('button', { name: 'Delete ride' }).click();
	await expect(page.getByRole('heading', { name: 'Rides' })).toBeVisible();
	await expect(page.getByRole('link', { name: /Evening spin/ })).toHaveCount(0);
	await expect(page.getByText('Deleted Evening spin')).toBeHidden({ timeout: 10_000 });
	await expect.poll(async () => ok(await user.api.GET('/v1/activities')).items.length).toBe(0);
});
