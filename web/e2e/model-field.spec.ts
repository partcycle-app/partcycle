import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

test('suggests models from the catalog while typing', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await page.goto(`/parts/${chain.id}/edit`);
	const sheet = page.getByRole('dialog', { name: 'Edit Chain A' });
	const model = sheet.getByRole('combobox', { name: 'Brand and model' });
	const results = sheet.getByRole('option');

	await model.click();
	await expect(results).not.toHaveCount(0);
	await page.keyboard.type('x12 kmc');
	await expect(results).toHaveText(['KMC X12']);
	// Escape closes the list only and keeps what was typed.
	await page.keyboard.press('Escape');
	await expect(results).toHaveCount(0);
	await expect(model).toHaveValue('x12 kmc');
	// With the keys only; Enter picks and does not save yet.
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('ControlOrMeta+a');
	await page.keyboard.type('kmc x11');
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('Enter');
	await expect(results).toHaveCount(0);
	await expect(model).toHaveValue(/^KMC X11/);
	// A tap on one picks it and puts the keyboard away.
	await model.fill('kmc x12');
	await sheet.getByRole('option', { name: 'KMC X12', exact: true }).click();
	await expect(results).toHaveCount(0);
	await expect(model).toHaveValue('KMC X12');
	await expect(model).not.toBeFocused();
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(page.getByText('Chain A saved')).toBeVisible();

	const saved = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })
	);
	expect(saved).toMatchObject({ brand: 'KMC', model: 'X12' });
	expect(saved.catalog_item_id).toBeTruthy();
});
