import { expect, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('marks what does not work yet and says so when pressed', async ({ page, user, isMobile }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const main = page.getByRole('main');

	await page.goto('/rides');
	if (!isMobile) {
		await expect(main.getByRole('textbox', { name: 'Search rides' })).toBeDisabled();
	}

	// Nothing to press in a marked row.
	await page.goto('/more');
	await expect(main.getByText('Change email address')).toBeVisible();
	await expect(main.getByRole('button', { name: /Change email address/ })).toHaveCount(0);

	if (!isMobile) {
		// Focusable, so that touch and keyboard learn why nothing happens.
		await page.goto(`/bikes/${bike.id}`);
		await main.getByRole('button', { name: 'Add part, coming soon' }).focus();
		await page.keyboard.press('Enter');
		await expect(page.getByText('Add part is coming soon')).toBeVisible();
	}

	await page.goto(`/parts/${chain.id}`);
	await main.getByRole('button', { name: /^More/ }).click();
	await expect(page.getByRole('menuitem', { name: /Edit reminders/ })).toBeDisabled();
});
