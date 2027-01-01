import type { Page } from '@playwright/test';
import { expect, ok, test } from './support/fixtures.ts';
import { gpxRide } from './support/gpx.ts';
import { bikeWithChain, hoursAgo } from './support/seed.ts';
import { stravaExport, withoutWorkers } from './support/strava.ts';

test('imports ride files and skips them the second time', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const files = [
		{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 },
		{ name: 'Evening spin', start: hoursAgo(3), minutes: 30, kmh: 24 }
	].map((ride) => ({
		name: `${ride.name}.gpx`,
		mimeType: 'application/gpx+xml',
		buffer: Buffer.from(gpxRide(ride))
	}));

	await page.goto('/rides');
	await page.getByRole('main').getByRole('link', { name: 'Import rides' }).click();
	await expect(page.getByRole('heading', { name: 'Import', exact: true })).toBeVisible();
	await expect(page.getByLabel('Rides go to')).toHaveValue('default');

	await page.locator('#ride-files').setInputFiles(files);
	const last = page.getByRole('region', { name: 'Last import' });
	await expect(last).toContainText('From 2 files');
	await expect(last).toContainText('2 rides added');

	await page.locator('#ride-files').setInputFiles(files);
	await expect(last).toContainText('0 rides added');
	await expect(last).toContainText('2 rides already there');

	const rides = ok(await user.api.GET('/v1/activities')).items;
	expect(rides).toHaveLength(2);
	expect(rides.every((r) => r.bike_id === bike.id)).toBe(true);
});

/** Keeps the addresses of what the page sends about Strava exports. */
function stravaRequests(page: Page): string[] {
	const paths: string[] = [];
	page.on('request', (request) => {
		const { pathname } = new URL(request.url());
		if (request.method() === 'POST' && pathname.startsWith('/v1/strava-imports')) {
			paths.push(pathname);
		}
	});
	return paths;
}

test('imports the Strava history and creates its bikes', async ({ page, user }) => {
	const zip = stravaExport(
		[
			{ id: 1, date: 'Sep 1, 2024, 8:00:00 AM', gear: 'Synapse', minutes: 90, km: 40 },
			{ id: 2, date: 'Sep 3, 2024, 8:00:00 AM', gear: 'Synapse', minutes: 60, km: 25 },
			{ id: 3, date: 'Sep 5, 2024, 8:00:00 AM', gear: 'Old MTB', minutes: 45, km: 12 },
			{ id: 4, date: 'Sep 7, 2024, 8:00:00 AM', gear: '', minutes: 30, km: 8 }
		],
		['Synapse', 'Old MTB']
	);

	const sent = stravaRequests(page);
	await page.goto('/');
	await page.getByRole('link', { name: 'Import Strava export' }).click();
	await page
		.locator('#strava-file')
		.setInputFiles({ name: 'export_1.zip', mimeType: 'application/zip', buffer: zip });

	const ready = page.getByRole('region', { name: /Strava export: 4 rides/ });
	await expect(ready).toBeVisible({ timeout: 20_000 });
	// Rides from 2024: both bikes default to "retired"; keep the Synapse.
	await expect(ready.getByLabel('Old MTB', { exact: true })).toHaveValue('create_retired');
	await ready.getByLabel('Synapse', { exact: true }).selectOption('create');
	await ready.getByLabel('Type of Synapse').selectOption('Road');
	await expect(ready.getByLabel('Rides without a bike')).toHaveValue('unassigned');
	// The browser has read the ZIP; only the rides were sent.
	expect(sent).toEqual(['/v1/strava-imports/parsed']);
	await ready.getByRole('button', { name: 'Import rides' }).click();

	const last = page.getByRole('region', { name: 'Last import' });
	await expect(last).toContainText('4 rides added');
	await expect(last).toContainText('2 new bikes in the garage');

	// The import is used up: coming back shows no pending export.
	await page.reload();
	await expect(page.getByRole('heading', { name: 'Import', exact: true })).toBeVisible();
	await expect(page.getByRole('region', { name: /Strava export: / })).toHaveCount(0);

	const bikes = ok(await user.api.GET('/v1/bikes', { params: { query: { status: 'all' } } })).items;
	expect(bikes.map((b) => [b.name, b.retired_at === null, b.bike_type])).toEqual(
		expect.arrayContaining([
			['Synapse', true, 'road'],
			['Old MTB', false, null]
		])
	);
});

test('takes files dropped anywhere on the page', async ({ page, user }) => {
	await bikeWithChain(user.api);
	const gpx = gpxRide({ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 });
	await page.goto('/rides/import');
	await expect(page.getByRole('heading', { name: 'Import', exact: true })).toBeVisible();

	const files = await page.evaluateHandle((content) => {
		const transfer = new DataTransfer();
		transfer.items.add(new File([content], 'morning.gpx', { type: 'application/gpx+xml' }));
		return transfer;
	}, gpx);
	await page.getByRole('main').dispatchEvent('drop', { dataTransfer: files });
	await expect(page.getByRole('region', { name: 'Last import' })).toContainText('1 ride added');
});

test('uploads the ZIP if the browser cannot read it', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await withoutWorkers(page);
	const sent = stravaRequests(page);
	await page.goto('/rides/import');
	await page.locator('#strava-file').setInputFiles({
		name: 'export_1.zip',
		mimeType: 'application/zip',
		buffer: stravaExport(
			[{ id: 1, date: 'Sep 1, 2024, 8:00:00 AM', gear: 'Synapse', minutes: 90, km: 40 }],
			['Synapse']
		)
	});
	await expect(page.getByRole('region', { name: /Strava export: 1 ride/ })).toBeVisible({
		timeout: 20_000
	});
	expect(sent).toEqual(['/v1/strava-imports']);
});

test('says what is wrong with a ZIP that is no export, without sending it', async ({
	page,
	user
}) => {
	await bikeWithChain(user.api);
	const sent = stravaRequests(page);
	await page.goto('/rides/import');
	await page.locator('#strava-file').setInputFiles({
		name: 'export_1.zip',
		mimeType: 'application/zip',
		buffer: Buffer.from('not a ZIP')
	});
	await expect(page.getByRole('alert')).toContainText('That file is not a ZIP.');
	expect(sent).toEqual([]);
});

test('refuses a ZIP over the size limit before the upload', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await withoutWorkers(page);
	await page.route('**/v1/strava-imports/limits', (route) =>
		route.fulfill({
			json: { max_bytes: 1024 * 1024 },
			headers: {
				'access-control-allow-origin': new URL(page.url()).origin,
				'access-control-allow-credentials': 'true'
			}
		})
	);
	await page.goto('/rides/import');
	await page.locator('#strava-file').setInputFiles({
		name: 'export_1.zip',
		mimeType: 'application/zip',
		buffer: Buffer.alloc(1024 * 1024 + 1)
	});
	await expect(page.getByRole('alert')).toContainText('over 1 MB. Delete the “media” folder');
});
