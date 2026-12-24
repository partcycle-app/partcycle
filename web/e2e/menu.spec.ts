import { expect, ok, test } from './support/fixtures.ts';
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
	await page.getByRole('dialog').getByRole('button', { name: 'Log lube' }).click();
	await expect(page.getByText('Logged lube')).toBeVisible();
	await expect(menu.getByRole('link', { name: bike.name, exact: true })).toBeVisible();

	await menu.getByRole('button', { name: 'Close menu' }).click();
	await page.reload();
	await expect(menu.getByRole('button', { name: 'Open menu' })).toBeVisible();
	await expect(menu.getByRole('link', { name: bike.name, exact: true })).toBeVisible();
});
