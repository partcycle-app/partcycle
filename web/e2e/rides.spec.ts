import { expect, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('imported rides count for the bike and its parts', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const rides = [
		{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 },
		{ name: 'Evening spin', start: hoursAgo(3), minutes: 30, kmh: 24 }
	];

	const report = await importRides(user.api, rides);
	expect(report).toMatchObject({ created: 2, duplicates: 0, conflicts: 0, failed: 0 });

	// The same files again are recognised and skipped.
	const again = await importRides(user.api, rides);
	expect(again).toMatchObject({ created: 0, duplicates: 2, failed: 0 });

	// 24 km + 12 km.
	await page.goto('/');
	const bikeLink = page.getByRole('main').getByRole('link', { name: new RegExp(`^${bike.name}`) });
	await expect(bikeLink).toContainText('36 km');

	await bikeLink.click();
	await expect(page.getByRole('heading', { name: bike.name })).toBeVisible();
	await page.getByRole('navigation', { name: 'Bike' }).getByRole('link', { name: 'Rides' }).click();
	await expect(page.getByRole('link', { name: 'Morning loop' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Evening spin' })).toBeVisible();

	await page.goto(`/parts/${chain.id}`);
	await expect(page.getByRole('heading', { name: chain.name })).toBeVisible();
	await expect(page.getByRole('main')).toContainText(/Ridden on this part\s*.*36 km/);
});
