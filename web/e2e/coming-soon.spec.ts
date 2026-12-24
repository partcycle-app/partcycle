import { expect, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('marks what does not work yet and says so when pressed', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const main = page.getByRole('main');

	await page.goto('/rides');
	if (!isMobile) {
		await expect(main.getByRole('textbox', { name: 'Search rides' })).toBeDisabled();
	}
	// Focusable, so that touch and keyboard learn why nothing happens.
	const sync = main.getByRole('button', { name: 'Sync, coming soon' });
	await sync.focus();
	await page.keyboard.press('Enter');
	await expect(page.getByText('Sync is coming soon')).toBeVisible();

	// Nothing to press in a marked row.
	await page.goto('/more');
	await expect(main.getByText('Export my data')).toBeVisible();
	await expect(main.getByRole('button', { name: /Export|Delete account/ })).toHaveCount(0);

	await page.goto(`/parts/${chain.id}`);
	await main.getByRole('button', { name: /^More/ }).click();
	await expect(page.getByRole('menuitem', { name: /Edit part/ })).toBeDisabled();
});
