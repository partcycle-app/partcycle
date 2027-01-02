import { expect, freshEmail, test } from './support/fixtures.ts';
import { legalUrls } from './support/env.ts';
import { loginCode } from './support/mailpit.ts';

test('signs in with an emailed code', async ({ page }) => {
	const email = freshEmail();

	await page.goto('/');
	await expect(page).toHaveURL(/\/sign-in$/);

	await expect(page.getByRole('link', { name: 'terms of service' })).toHaveAttribute(
		'href',
		legalUrls.terms
	);
	await expect(page.getByRole('link', { name: 'privacy policy' })).toHaveAttribute(
		'href',
		legalUrls.privacy
	);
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

test('says in a sentence when another code could not be sent', async ({ page }) => {
	await page.goto('/sign-in');
	await page.getByLabel('Email').fill(freshEmail());
	await page.getByRole('button', { name: 'Send code' }).click();
	const again = page.getByRole('button', { name: /^Send again/ });
	await expect(again).toBeDisabled();
	await page.clock.install();
	await page.reload();
	await page.clock.fastForward(31_000);
	await page.route('**/v1/login-codes', (route) => route.abort('aborted'), { times: 1 });
	await again.click();
	await expect(page.getByRole('alert')).toHaveText('Check your connection and try again.');
	await again.click();
	await expect(page.getByRole('alert')).toHaveCount(0);
	await expect(again).toBeDisabled();
});
