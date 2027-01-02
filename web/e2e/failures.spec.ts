import type { Page } from '@playwright/test';
import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';
import { stravaExport, withoutWorkers } from './support/strava.ts';

/**
 * Answers `times` requests as a server in trouble would. Not with a 5xx: the
 * fixture fails tests on those.
 */
async function refuse(page: Page, url: string, method: string, times: number): Promise<void> {
	let left = times;
	await page.route(url, async (route) => {
		if (route.request().method() !== method || left === 0) {
			await route.fallback();
			return;
		}
		left -= 1;
		await route.fulfill({
			status: 429,
			contentType: 'application/problem+json',
			json: { type: 'about:blank', title: 'Too Many Requests', status: 429 }
		});
	});
}

const morning = { name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 };

test('a deleted ride is gone even when the app is left right away', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await page.goto('/rides');
	await page.getByRole('link', { name: /Morning loop/ }).click();
	await page.getByRole('button', { name: 'Delete' }).click();
	await expect(page.getByText('Deleted Morning loop')).toBeVisible();

	await page.goto('about:blank');
	await expect.poll(async () => ok(await user.api.GET('/v1/activities')).items.length).toBe(0);
});

test('a ride that could not be deleted comes back with a message', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await refuse(page, '**/v1/activities/*', 'DELETE', 1);
	await page.goto('/rides');
	await page.getByRole('link', { name: /Morning loop/ }).click();
	await page.getByRole('button', { name: 'Delete' }).click();
	await expect(page.getByText('Deleted Morning loop')).toBeVisible();
	await expect(page.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);

	await expect(page.getByText('The ride could not be deleted')).toBeVisible({ timeout: 10_000 });
	await expect(page.getByRole('link', { name: /Morning loop/ })).toBeVisible();
});

test('leads to the sign-in when the session has ended', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/');
	await expect(page.getByRole('main').getByRole('link', { name: /Grinder/ })).toBeVisible();
	await user.api.DELETE('/v1/sessions/current');

	await page.getByRole('link', { name: 'Rides', exact: true }).click();
	await expect(page).toHaveURL(/\/sign-in$/);
	await expect(page.getByText('Sign in with a code.')).toBeVisible();
});

test('a page that could not be loaded can be tried again', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await page.goto('/');
	// The garage asks for rides too; the refusal is for the rides page.
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
	await refuse(page, '**/v1/activities?*', 'GET', 1);
	await page.getByRole('link', { name: 'Rides', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'This page could not be loaded' })).toBeVisible();
	// The connection is fine.
	await expect(page.getByText('Something went wrong on our side.')).toBeVisible();

	await page.getByRole('button', { name: 'Try again' }).click();
	await expect(page.getByRole('link', { name: /Morning loop/ })).toBeVisible();
});

test('keeps asking for a Strava import after an error', async ({ page, user }) => {
	const zip = stravaExport(
		[{ id: 1, date: 'Sep 1, 2024, 8:00:00 AM', gear: 'Synapse', minutes: 90, km: 40 }],
		['Synapse']
	);
	await bikeWithChain(user.api);
	// Only an export that the server reads is asked for again.
	await withoutWorkers(page);
	await page.goto('/rides/import');
	// An id, not `limits`.
	await refuse(page, '**/v1/strava-imports/*-*', 'GET', 1);
	await page
		.locator('#strava-file')
		.setInputFiles({ name: 'export_1.zip', mimeType: 'application/zip', buffer: zip });
	await expect(page.getByText('Trying again')).toBeVisible();
	const ready = page.getByRole('region', { name: /Strava export: 1 ride/ });
	await expect(ready).toBeVisible({ timeout: 20_000 });
	await expect(page.getByText('Trying again')).toHaveCount(0);

	// Found again without anything kept in the browser.
	await page.evaluate(() => {
		localStorage.clear();
	});
	await page.reload();
	await expect(ready).toBeVisible();
	await ready.getByRole('button', { name: 'Discard' }).click();
	await expect(ready).toHaveCount(0);
});
