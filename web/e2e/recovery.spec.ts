import type { Page } from '@playwright/test';
import { expect, ok, test } from './support/fixtures.ts';
import { gpxRide } from './support/gpx.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';
import { stravaExport } from './support/strava.ts';

// What the app does when a request gets no answer in the middle of things.

/** Drops `times` requests as a lost connection would. */
async function lose(page: Page, url: string, method: string, times: number): Promise<void> {
	let left = times;
	await page.route(url, async (route) => {
		if (route.request().method() !== method || left === 0) {
			await route.fallback();
			return;
		}
		left -= 1;
		await route.abort('aborted');
	});
}

const morning = { name: 'Morning loop', start: hoursAgo(9), minutes: 60, kmh: 24 };
const lunch = { name: 'Lunch lap', start: hoursAgo(6), minutes: 30, kmh: 24 };

test('logs a service and its swap together, or neither', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	const other = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	const spare = ok(
		await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } })
	);
	const logged = async (): Promise<number> =>
		ok(await user.api.GET('/v1/components/{id}/services', { params: { path: { id: chain.id } } }))
			.items.length;
	await page.goto(`/parts/${chain.id}/service`);
	await page.getByRole('radio', { name: 'Lube' }).click();
	await page.getByRole('checkbox', { name: /Swap to Chain B/ }).check();
	const log = page.getByRole('button', { name: 'Log lube' });

	await lose(page, '**/v1/services', 'POST', 1);
	await log.click();
	await expect(page.getByRole('alert')).toContainText('Check your connection');

	// Meanwhile another device puts the spare on another bike.
	const path = { id: spare.id };
	const at = hoursAgo(1).toISOString();
	const body = { parent_id: other.id, slot: 'chain', at };
	ok(await user.api.POST('/v1/components/{id}/mount', { params: { path }, body }));
	await log.click();
	await expect(page.getByRole('alert')).toContainText('mounted already');
	expect(await logged()).toBe(0);

	ok(
		await user.api.POST('/v1/components/{id}/unmount', {
			params: { path },
			body: { at: new Date().toISOString() }
		})
	);
	await log.click();
	await expect(page.getByText('Logged lube, now on Chain B')).toBeVisible();
	expect(await logged()).toBe(1);
});

test('says when Undo did not work, and tries again', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await lose(page, '**/v1/services/*', 'DELETE', 1);
	await page.goto(`/parts/${chain.id}/service`);
	await page.getByRole('radio', { name: 'Lube' }).click();
	await page.getByRole('button', { name: 'Log lube' }).click();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(page.getByText('Could not undo.')).toBeVisible();
	await page.getByRole('button', { name: 'Try again' }).click();

	const path = { id: chain.id };
	await expect
		.poll(
			async () =>
				ok(await user.api.GET('/v1/components/{id}/services', { params: { path } })).items.length
		)
		.toBe(0);
	await expect(page.getByText('Could not undo.')).toHaveCount(0);
});

test('deletes a ride for good when signing out right after', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await page.goto('/rides');
	await page.getByRole('link', { name: /Morning loop/ }).click();
	await page.getByRole('button', { name: 'Delete' }).click();
	await expect(page.getByText('Deleted Morning loop')).toBeVisible();
	const deleted = page.waitForResponse(
		(response) =>
			response.request().method() === 'DELETE' && response.url().includes('/v1/activities/')
	);
	await page.getByRole('link', { name: /^(More|Settings)$/ }).click();
	await page.getByRole('button', { name: 'Sign out', exact: true }).click();
	expect((await deleted).status()).toBe(204);
	await expect(page).toHaveURL(/\/sign-in$/);
});

test('pushes back after "Measure" was chosen', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 10_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [morning]);
	await page.goto(`/parts/${chain.id}/service`);
	await page.getByRole('radio', { name: 'Measure', exact: true }).click();
	await page.getByRole('radio', { name: 'Push back' }).click();
	await page.getByRole('button', { name: /^Push back/ }).click();
	await expect(page.getByText(/^Pushed back/)).toBeVisible();
});

test('shows the rides of the chosen bike, or none', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const second = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	await importRides(user.api, [morning]);
	await importRides(user.api, [lunch], second.id);
	await page.goto('/rides');
	const main = page.getByRole('main');
	await expect(main.getByRole('link', { name: /Morning loop/ })).toBeVisible();
	await lose(page, '**/v1/activities?*', 'GET', 1);
	await page.getByRole('radio', { name: 'Commuter' }).click();
	await expect(main.getByRole('alert')).toBeVisible();
	await expect(main.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);
	await main.getByRole('button', { name: 'Try again' }).click();
	await expect(main.getByRole('link', { name: /Lunch lap/ })).toBeVisible();

	// The arrow keys choose too, and the row is one stop for Tab.
	const chosen = page.getByRole('radio', { name: 'Commuter' });
	await chosen.focus();
	await page.keyboard.press('ArrowLeft');
	await expect(page.getByRole('radio', { name: bike.name })).toBeChecked();
	await expect(main.getByRole('link', { name: /Morning loop/ })).toBeVisible();
	await page.keyboard.press('Tab');
	await expect(page.getByRole('radio').and(page.locator(':focus'))).toHaveCount(0);
});

test('shows the ride that was kept in the list of the chosen bike', async ({
	page,
	user,
	isMobile
}) => {
	const { bike } = await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await importRides(user.api, [{ ...morning, name: 'Long version', start: hoursAgo(8.5) }]);
	await page.goto('/rides');
	const main = page.getByRole('main');
	await page.getByRole('radio', { name: bike.name }).click();
	await expect(main.getByRole('link', { name: /Morning loop/ })).toBeVisible();
	if (!isMobile) {
		// The pane would still ask for the ride that goes.
		await page.getByRole('complementary').getByRole('button', { name: 'Close' }).click();
	}
	await page
		.getByRole('region', { name: 'Same ride twice' })
		.getByRole('button', { name: /Long version/ })
		.click();
	await expect(main.getByRole('link', { name: /Long version/ })).toBeVisible({ timeout: 10_000 });
	await expect(main.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);
	await expect(page.getByRole('radio', { name: bike.name })).toBeChecked();
});

test('keeps older rides up to date after "Load more"', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'On a phone a ride is a page of its own, and the list starts over.');
	await bikeWithChain(user.api);
	await importRides(
		user.api,
		Array.from({ length: 55 }, (_, i) => ({
			name: `Ride ${String(i + 1)}`,
			start: hoursAgo(3 + i * 2),
			minutes: 30,
			kmh: 24
		}))
	);
	await page.goto('/rides');
	const main = page.getByRole('main');
	await main.getByRole('button', { name: 'Load more' }).click();
	await expect(main.getByRole('link', { name: 'Ride 55' })).toBeVisible();

	// Deleted on another device; the next change here brings it up to date.
	const all = ok(await user.api.GET('/v1/activities', { params: { query: { limit: 200 } } })).items;
	const last = all.find((ride) => ride.name === 'Ride 55');
	await user.api.DELETE('/v1/activities/{id}', { params: { path: { id: last?.id ?? '' } } });
	await main.getByRole('link', { name: /^Ride 1\b/ }).click();
	await page.getByRole('button', { name: 'Delete' }).click();
	await expect(page.getByText('Deleted Ride 1')).toBeVisible();
	await expect(main.getByRole('link', { name: 'Ride 55' })).toHaveCount(0, { timeout: 10_000 });
	await expect(main.getByRole('link', { name: 'Ride 54' })).toBeVisible();
});

test('takes files that are added while others upload', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/rides/import');
	await expect(page.getByRole('heading', { name: 'Import', exact: true })).toBeVisible();
	let release = (): void => undefined;
	const held = new Promise<void>((resolve) => {
		release = resolve;
	});
	await page.route('**/v1/activities/import', async (route) => {
		await held;
		await route.fallback();
	});
	const drop = async (ride: typeof morning): Promise<void> => {
		const data = await page.evaluateHandle(
			({ name, text }) => {
				const transfer = new DataTransfer();
				transfer.items.add(new File([text], `${name}.gpx`));
				return transfer;
			},
			{ name: ride.name, text: gpxRide(ride) }
		);
		await page.locator('body').dispatchEvent('drop', { dataTransfer: data });
	};
	await drop(morning);
	await drop(lunch);
	await expect(page.getByText(/Uploading .*, then 1 more/)).toBeVisible();
	release();
	await expect(page.getByText('2 rides added')).toBeVisible();
	await expect(page.getByText('From 2 files')).toBeVisible();
});

test('offers the bikes of a Strava export right after the import', async ({ page, user }) => {
	await bikeWithChain(user.api);
	const zip = stravaExport(
		[{ id: 1, date: 'Sep 1, 2024, 8:00:00 AM', gear: 'Synapse', minutes: 90, km: 40 }],
		['Synapse']
	);
	await page.goto('/rides/import');
	const target = page.getByLabel('Rides go to');
	await expect(target).not.toContainText('Synapse');
	await page
		.locator('#strava-file')
		.setInputFiles({ name: 'export_1.zip', mimeType: 'application/zip', buffer: zip });
	const ready = page.getByRole('region', { name: /Strava export: 1 ride/ });
	await ready.getByLabel('Synapse', { exact: true }).selectOption('create');
	await ready.getByRole('button', { name: 'Import rides' }).click();
	await expect(page.getByText('1 ride added')).toBeVisible();
	await expect(target).toContainText('Synapse');
});

test('adds a bike once after the connection was lost', async ({ page, user, isMobile }) => {
	await page.goto('/bikes/new');
	const next = page.getByRole('button', { name: isMobile ? 'Continue' : 'Add bike' });
	await page.getByText('MTB hardtail').click();
	if (isMobile) {
		await next.click();
	}
	await page.getByLabel('Name').fill('Trail');
	if (isMobile) {
		await next.click();
		await expect(page.getByRole('heading', { name: 'Reminders' })).toBeVisible();
	}
	await lose(page, '**/v1/bikes', 'POST', 1);
	const add = page.getByRole('button', { name: /^Add bike/ });
	await add.click();
	await expect(page.getByRole('alert')).toContainText('Check your connection');
	// What was filled in is still there.
	await add.click();
	await expect(page.getByText('Trail added')).toBeVisible();
	expect(ok(await user.api.GET('/v1/bikes')).items.map((bike) => bike.name)).toEqual(['Trail']);
});

test('opens an address of a wide screen on a phone', async ({ page, user, isMobile }) => {
	test.skip(!isMobile, 'Wide screens open the pane.');
	const { bike, chain } = await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	const [ride] = ok(await user.api.GET('/v1/activities')).items;
	await page.goto(`/rides?ride=${ride?.id ?? ''}`);
	await expect(page).toHaveURL(new RegExp(`/rides/${ride?.id ?? ''}$`));
	await page.goto(`/bikes/${bike.id}?part=${chain.id}`);
	await expect(page).toHaveURL(new RegExp(`/parts/${chain.id}$`));
	await page.goto(`/parts?part=${chain.id}`);
	await expect(page).toHaveURL(new RegExp(`/parts/${chain.id}$`));
	await page.goto('/parts?add=&type=chain');
	await expect(page).toHaveURL(/\/parts\/new\?type=chain$/);
});

test('the pane recovers after a part could not be loaded', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'The pane is for wide screens.');
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	const row = page.getByRole('row', { name: /Chain A/ });
	await expect(row).toBeVisible();
	const pane = page.getByRole('complementary');
	await page.goto('/parts');
	await expect(page.getByRole('heading', { name: 'Parts' })).toBeVisible();
	await lose(page, '**/v1/component-types*', 'GET', 1);
	await page.getByRole('radio', { name: 'Mounted' }).click();
	await row.click();
	await expect(pane.getByText("Couldn't load this part.")).toBeVisible();
	await pane.getByRole('button', { name: 'Try again' }).click();
	await expect(pane.getByRole('heading', { name: chain.name })).toBeVisible();
});

test('a retired bike is named on its rides', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'The pane is for wide screens.');
	const { bike } = await bikeWithChain(user.api);
	await importRides(user.api, [morning]);
	await user.api.POST('/v1/bikes/{id}/retire', {
		params: { path: { id: bike.id } },
		body: { at: new Date().toISOString(), parts: 'stock' }
	});
	await page.goto(`/bikes/${bike.id}/rides`);
	await expect(page.getByRole('complementary').getByLabel('Ridden on')).toHaveValue(bike.id);
});
