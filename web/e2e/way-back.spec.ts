import { expect, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(!isMobile, 'Wide screens open entries and rides beside their table.');
});

test('goes back to the tab of the bike something was opened from', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const main = page.getByRole('main');
	const back = main.getByRole('link', { name: 'Back', exact: true });

	await page.goto('/');
	await main.getByRole('link', { name: /Grinder/ }).click();
	await expect(page).toHaveURL(`/bikes/${bike.id}`);
	await main.getByRole('link', { name: 'Log', exact: true }).click();
	await main.getByRole('link', { name: /Chain A/ }).click();
	await expect(page).toHaveURL(/\/parts\//);
	await back.click();
	await expect(page).toHaveURL(`/bikes/${bike.id}/log`);

	await main.getByRole('link', { name: 'Rides', exact: true }).click();
	await main.getByRole('link', { name: /Morning loop/ }).click();
	await expect(page).toHaveURL(/\/rides\/[^/]+$/);
	// The history is still known after a reload.
	await page.reload();
	await back.click();
	await expect(page).toHaveURL(`/bikes/${bike.id}/rides`);

	// The tabs are one page: one step out of the bike.
	await back.click();
	await expect(page).toHaveURL('/');
});

test('goes back to the bike after deleting one of its rides', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	await page.goto(`/bikes/${bike.id}/rides`);
	await page.getByRole('link', { name: /Morning loop/ }).click();
	await page.getByRole('button', { name: 'Delete ride' }).click();
	await expect(page).toHaveURL(`/bikes/${bike.id}/rides`);
	await expect(page.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);
});

test('goes to the page above when a page was opened directly', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const back = page.getByRole('main').getByRole('link', { name: 'Back', exact: true });

	await page.goto(`/parts/${chain.id}`);
	await back.click();
	await expect(page).toHaveURL(`/bikes/${bike.id}`);
	// Not back to the part.
	await back.click();
	await expect(page).toHaveURL('/');
});

test('goes back in browsers without the Navigation API', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await page.addInitScript(() => {
		Reflect.deleteProperty(window, 'navigation');
	});
	await page.goto(`/bikes/${bike.id}/log`);
	expect(await page.evaluate(() => 'navigation' in window)).toBe(false);
	const main = page.getByRole('main');
	await main.getByRole('link', { name: /Chain A/ }).click();
	// The page of the bike has a way back, too; it stays until the part is shown.
	await expect(main.getByRole('heading', { name: 'Chain A', level: 1 })).toBeVisible();
	await main.getByRole('link', { name: 'Back', exact: true }).click();
	await expect(page).toHaveURL(`/bikes/${bike.id}/log`);
});
