import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

test('lists the parts by where they are and finds one', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	for (const [name, type] of [
		['Spare chain', 'chain'],
		['Resin pads', 'pads'],
		['Worn chain', 'chain']
	] as const) {
		const part = ok(await user.api.POST('/v1/components', { body: { name, type } }));
		if (name === 'Worn chain') {
			ok(
				await user.api.PATCH('/v1/components/{id}', {
					params: { path: { id: part.id } },
					body: { retired_at: new Date().toISOString() }
				})
			);
		}
	}

	await page.goto('/parts');
	const main = page.getByRole('main');
	await expect(main.getByRole('link', { name: /^Spare chain/ })).toBeVisible();
	await expect(main.getByRole('link', { name: /^Resin pads/ })).toBeVisible();
	await expect(main.getByRole('link', { name: new RegExp(chain.name) })).toHaveCount(0);

	if (isMobile) {
		await page.getByRole('button', { name: 'Search' }).click();
	}
	await page.getByRole('textbox', { name: 'Search parts' }).fill('pads');
	await expect(main.getByRole('link', { name: /Spare chain/ })).toHaveCount(0);
	await expect(main.getByRole('link', { name: /^Resin pads/ })).toBeVisible();
	await page.getByRole('textbox', { name: 'Search parts' }).fill('');

	await page.getByRole('radio', { name: 'Retired' }).click();
	await main.getByRole('link', { name: /Worn chain/ }).click();
	await expect(page.getByRole('heading', { name: 'Worn chain' })).toBeVisible();
	await expect(page.getByText(/retired/).first()).toBeVisible();
	await expect(main.getByRole('link', { name: 'Service', exact: true })).toHaveCount(0);

	if (isMobile) {
		// Back on the list, the choice is as it was.
		await page.goBack();
		await expect(page.getByRole('radio', { name: 'Retired' })).toBeChecked();
	}
	await page.getByRole('radio', { name: 'Mounted' }).click();
	await expect(main.getByRole('link', { name: new RegExp(`^${chain.name}`) })).toBeVisible();
});
