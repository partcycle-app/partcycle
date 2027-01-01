import { expect, ok, test } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('the menu counts what is due, follows a service and stays closed', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'Phones have the tab bar.');
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto('/');
	const menu = page.getByRole('navigation', { name: 'Main' });
	await menu.getByRole('link', { name: `${bike.name}, 1 due` }).click();
	await expect(menu.getByRole('link', { name: bike.name })).toHaveAttribute('aria-current', 'page');

	// The count goes as soon as the service is logged, without a reload.
	await page.goto(`/parts/${chain.id}/service`);
	await partForm(page, isMobile).getByRole('button', { name: 'Log lube' }).click();
	await expect(page.getByText('Logged lube')).toBeVisible();
	await expect(menu.getByRole('link', { name: bike.name, exact: true })).toBeVisible();

	await menu.getByRole('button', { name: 'Close menu' }).click();
	await page.reload();
	await expect(menu.getByRole('button', { name: 'Open menu' })).toBeVisible();
	await expect(menu.getByRole('link', { name: bike.name, exact: true })).toBeVisible();
});

test('the closed menu opens over the page under the mouse', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'Phones have the tab bar.');
	const { bike } = await bikeWithChain(user.api);
	await page.goto('/');
	const menu = page.getByRole('navigation', { name: 'Main' });
	const name = menu.getByText(bike.name, { exact: true });
	const left = async (): Promise<number> => (await page.getByRole('main').boundingBox())?.x ?? -1;
	await expect(name).toBeVisible();
	const wide = await left();
	const logo = menu.getByRole('link', { name: 'PartCycle' });
	await expect(logo).toBeVisible();

	// Closed with the mouse still on it: it stays closed.
	await menu.getByRole('button', { name: 'Close menu' }).click();
	await expect(name).toBeHidden();
	const narrow = 72;
	await expect.poll(left).toBe(narrow);

	await page.mouse.move(900, 400);
	await menu.getByRole('link', { name: 'Parts' }).hover();
	await expect(name).toBeVisible();
	expect(await left()).toBe(narrow);
	// The button stays where the mouse goes for it, so there is no logo yet.
	await expect(logo).toBeHidden();
	await page.mouse.move(900, 400);
	await expect(name).toBeHidden();

	// A click keeps it open, and the page makes room.
	await menu.getByRole('button', { name: 'Open menu' }).click();
	await page.mouse.move(900, 400);
	await expect.poll(left).toBe(wide);
	await expect(name).toBeVisible();

	await menu.getByRole('link', { name: 'Parts' }).click();
	await expect(page).toHaveURL('/parts');
	await logo.click();
	await expect(page).toHaveURL('/');
});
