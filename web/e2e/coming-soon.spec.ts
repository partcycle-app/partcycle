import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('marks what does not work yet and says so when pressed', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const main = page.getByRole('main');

	await page.goto('/rides');
	if (!isMobile) {
		await expect(main.getByRole('textbox', { name: 'Search rides' })).toBeDisabled();
	}

	// Nothing to press in a marked row.
	await page.goto('/more');
	await expect(main.getByText('Export my data')).toBeVisible();
	await expect(main.getByRole('button', { name: /Export|Delete account/ })).toHaveCount(0);

	const spare = ok(
		await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } })
	);
	await page.goto(`/parts/${spare.id}`);
	// Focusable, so that touch and keyboard learn why nothing happens.
	const retire = main.getByRole('button', { name: 'Retire, coming soon' });
	await retire.focus();
	await page.keyboard.press('Enter');
	await expect(page.getByText('Retire is coming soon')).toBeVisible();

	await page.goto(`/parts/${chain.id}`);
	await main.getByRole('button', { name: /^More/ }).click();
	await expect(page.getByRole('menuitem', { name: /Edit part/ })).toBeDisabled();
});
