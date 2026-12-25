import { expect, freshEmail, test } from './support/fixtures.ts';
import { loginCode } from './support/mailpit.ts';

test('signs in with an emailed code', async ({ page }) => {
	const email = freshEmail();

	await page.goto('/');
	await expect(page).toHaveURL(/\/sign-in$/);

	await page.getByLabel('Email').fill(email);
	await page.getByRole('button', { name: 'Send code' }).click();
	await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
	await expect(page.getByText(email)).toBeVisible();

	const code = await loginCode(email);
	// A wrong code first: the code field must say so and let the user retry.
	const wrong = code === '000000' ? '111111' : '000000';
	const field = page.getByRole('textbox');
	await field.fill(wrong);
	await expect(page.getByRole('alert')).toBeVisible();

	await field.fill(code);
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
	await expect(page.getByText('Add your first bike')).toBeVisible();

	// The session survives a reload.
	await page.reload();
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
});
