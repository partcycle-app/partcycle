import { expect, test } from './support/fixtures.ts';

test('has a manifest for the home screen', async ({ page, browserName }) => {
	test.skip(browserName !== 'chromium', 'Only Chromium tells how it read the manifest.');
	await page.goto('/sign-in');
	const browser = await page.context().newCDPSession(page);
	const { url, errors, data } = await browser.send('Page.getAppManifest');
	expect(new URL(url).pathname).toBe('/manifest.webmanifest');
	expect(errors).toEqual([]);
	expect(JSON.parse(data ?? '{}')).toMatchObject({ name: 'PartCycle', display: 'standalone' });
});

test('colours the status bar like the theme', async ({ page, user }) => {
	expect(user.email).not.toBe('');
	await page.emulateMedia({ colorScheme: 'light' });
	await page.goto('/more');
	const bar = page.locator('meta[name="theme-color"]');
	await expect(bar).toHaveAttribute('content', '#edf1f4');
	await page.getByRole('radio', { name: 'Dark' }).click();
	await expect(bar).toHaveAttribute('content', '#0d1115');
	await page.reload();
	await expect(bar).toHaveAttribute('content', '#0d1115');
	await page.getByRole('radio', { name: 'System' }).click();
	await expect(bar).toHaveAttribute('content', '#edf1f4');
});
