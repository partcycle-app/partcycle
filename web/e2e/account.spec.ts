import { readFile } from 'node:fs/promises';
import { expect, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

test('exports all data as a ZIP', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more');
	const downloading = page.waitForEvent('download');
	await page.getByRole('button', { name: 'Export my data' }).click();
	const download = await downloading;
	expect(download.suggestedFilename()).toMatch(/^partcycle-export-\d{4}-\d\d-\d\d\.zip$/);
	const file = await readFile(await download.path());
	expect(file.subarray(0, 2).toString()).toBe('PK');
	// File names are not packed.
	expect(file.includes('csv/parts.csv')).toBe(true);
});

test('says why the export failed', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more');
	await page.route('**/v1/users/me/export', (route) =>
		route.fulfill({
			status: 429,
			contentType: 'application/problem+json',
			json: { type: 'about:blank', title: 'Too Many Requests', status: 429 }
		})
	);
	await page.getByRole('button', { name: 'Export my data' }).click();
	await expect(page.getByRole('alert')).toContainText('Too many tries');
});

test('deletes the account once its address is typed', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more');
	await page.getByRole('button', { name: 'Delete account' }).click();
	const sheet = page.getByRole('dialog', { name: 'Delete account' });
	// To take the data along first.
	await expect(sheet.getByRole('button', { name: 'Export my data' })).toBeVisible();

	const confirm = sheet.getByRole('button', { name: 'Delete account' });
	await confirm.click();
	await expect(sheet.getByRole('alert')).toContainText('Type the address');
	await sheet.getByLabel('Type your email address').fill('someone@example.com');
	await confirm.click();
	await expect(sheet.getByRole('alert')).toContainText('Type the address');
	expect((await user.api.GET('/v1/users/me')).response.status).toBe(200);

	await sheet.getByLabel('Type your email address').fill(` ${user.email.toUpperCase()}`);
	await confirm.click();
	await expect(page).toHaveURL(/\/sign-in$/);
	await expect(page.getByText('Your account is deleted.')).toBeVisible();
	expect((await user.api.GET('/v1/users/me')).response.status).toBe(401);
});
