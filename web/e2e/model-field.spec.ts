import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

test('suggests brands, then only the models of the one picked', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await page.goto(`/parts/${chain.id}/edit`);
	const sheet = page.getByRole('dialog', { name: 'Edit Chain A' });
	const brand = sheet.getByRole('combobox', { name: 'Brand' });
	const model = sheet.getByRole('combobox', { name: 'Model' });
	const results = sheet.getByRole('option');

	// A tap on one picks it and puts the keyboard away.
	await brand.click();
	await expect(results.filter({ hasText: 'Shimano' })).toBeVisible();
	await page.keyboard.type('km');
	await expect(results).toHaveText(['KMC']);
	await results.click();
	await expect(results).toHaveCount(0);
	await expect(brand).toHaveValue('KMC');
	await expect(brand).not.toBeFocused();

	await model.click();
	await expect(results.filter({ hasText: /^\s*X12\s*$/ })).toBeVisible();
	await expect(results.filter({ hasText: 'CN-' })).toHaveCount(0);
	await page.keyboard.type('x12');
	// Escape closes the list only and keeps what was typed.
	await page.keyboard.press('Escape');
	await expect(results).toHaveCount(0);
	await expect(model).toHaveValue('x12');
	// With the keys only; Enter picks and does not save yet.
	await page.keyboard.press('ControlOrMeta+a');
	await page.keyboard.type('x12');
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('Enter');
	await expect(results).toHaveCount(0);
	await expect(model).toHaveValue(/^X12/);

	// Another brand does not make it.
	await brand.fill('shim');
	await results.filter({ hasText: 'Shimano' }).click();
	await expect(model).toHaveValue('');

	// Without a brand the model says it.
	await brand.fill('');
	await model.fill('x12 kmc');
	await expect(results).toHaveText(['KMC X12']);
	await results.click();
	await expect(brand).toHaveValue('KMC');
	await expect(model).toHaveValue('X12');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(page.getByText('Chain A saved')).toBeVisible();

	const saved = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })
	);
	expect(saved).toMatchObject({ brand: 'KMC', model: 'X12' });
	expect(saved.catalog_item_id).toBeTruthy();
});
