import { expect, test } from './support/fixtures.ts';

test('signs out from settings', async ({ page, user }) => {
	await page.goto('/');
	await page.getByRole('link', { name: 'Account and settings' }).click();
	await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
	await expect(page.getByText(user.email)).toBeVisible();

	await page.getByRole('button', { name: 'Sign out', exact: true }).click();
	await expect(page).toHaveURL(/\/sign-in$/);

	// The session is gone on the server too, not only in this tab.
	await page.goto('/');
	await expect(page).toHaveURL(/\/sign-in$/);
	expect((await user.api.GET('/v1/users/me')).response.status).toBe(401);
});

test('signs out on all devices', async ({ page, user }) => {
	await page.goto('/more');
	await page.getByRole('button', { name: 'Sign out on all devices' }).click();
	await expect(page).toHaveURL(/\/sign-in$/);
	expect((await user.api.GET('/v1/users/me')).response.status).toBe(401);
});
