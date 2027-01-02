import type { Page } from '@playwright/test';
import { expect, test } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { bikeWithChain } from './support/seed.ts';

/** Holds back the API calls that match until the returned function is called. */
async function hold(page: Page, url: string | RegExp, method = 'GET'): Promise<() => void> {
	let release = (): void => undefined;
	const released = new Promise<void>((resolve) => {
		release = resolve;
	});
	await page.route(url, async (route) => {
		if (route.request().method() === method) {
			await released;
		}
		await route.continue();
	});
	return release;
}

test('a slow start shows the bike, then offers to try again', async ({ page, user }) => {
	expect(user.email).toBeTruthy();
	await page.clock.install();
	const release = await hold(page, '**/v1/users/me');
	await page.goto('/');
	await expect(page.getByRole('img', { name: 'Loading' })).toBeVisible();
	const retry = page.getByRole('button', { name: 'Try again' });
	await expect(retry).toBeHidden();
	await page.clock.fastForward(10_000);
	await expect(retry).toBeVisible();

	release();
	await expect(page.getByRole('main')).toBeVisible();
	await expect(page.getByRole('img', { name: 'Loading' })).toHaveCount(0);
});

test('a slow page change keeps the old page and shows a bar', async ({ page, user }) => {
	expect(user.email).toBeTruthy();
	await page.goto('/more');
	const release = await hold(page, /\/v1\/activities/);
	await page.clock.install();
	await page
		.getByRole('navigation', { name: 'Main' })
		.getByRole('link', { name: 'Rides', exact: true })
		.click();
	const bar = page.getByRole('progressbar', { name: 'Loading' });
	await expect(bar).toBeHidden();
	await page.clock.fastForward(300);
	await expect(bar).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
	await page.clock.fastForward(10_000);
	await expect(page.getByText('Your connection seems slow')).toBeVisible();

	release();
	await expect(page.getByRole('heading', { name: 'Rides', level: 1 })).toBeVisible();
	await expect(bar).toHaveCount(0);
});

test('a button that saves cannot be pressed twice', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	await page.goto(`/parts/${chain.id}/service`);
	let saved = 0;
	page.on('request', (request) => {
		if (request.method() === 'POST' && request.url().endsWith('/v1/services')) {
			saved += 1;
		}
	});
	const release = await hold(page, '**/v1/services', 'POST');
	const save = partForm(page, isMobile).getByRole('button', { name: /^Log / });
	await save.click();
	await expect(save).toHaveAttribute('aria-busy', 'true');
	await expect(save.locator('[data-ring]')).toBeVisible();
	await save.press('Enter');
	await save.click({ force: true });

	release();
	await expect(page.getByText(/^Logged/)).toBeVisible();
	expect(saved).toBe(1);
});
