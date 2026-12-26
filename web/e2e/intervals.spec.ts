import type { Page } from '@playwright/test';
import { setDay } from './support/pick-day.ts';
import { intervalsUrl } from './support/env.ts';
import { expect, ok, test, type Api } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

const provider = { params: { path: { provider: 'intervals' as const } } };

/** Changes the account at the fake Intervals.icu. */
async function atIntervals(key: string, change: { revoked?: boolean; newRide?: boolean }) {
	await fetch(`${intervalsUrl}/test/${key}`, { method: 'POST', body: JSON.stringify(change) });
}

/** Links through the API and waits for the first sync. Returns the key. */
async function linked(api: Api, bikeId: string): Promise<string> {
	const key = crypto.randomUUID();
	ok(
		await api.PUT('/v1/integrations/{provider}', {
			...provider,
			body: { method: 'api_key', api_key: key }
		})
	);
	ok(
		await api.POST('/v1/integrations/{provider}/setup', {
			...provider,
			body: { bikes: [{ key: 'b1', action: 'assign', bike_id: bikeId }] }
		})
	);
	await expect
		.poll(async () => ok(await api.GET('/v1/integrations/{provider}', provider)).synced_at, {
			timeout: 15_000
		})
		.toBeTruthy();
	return key;
}

const connection = (page: Page) => page.getByRole('region', { name: 'Connection' });

test('connects at Intervals.icu, matches the bikes and brings in the rides', async ({
	page,
	user
}) => {
	const { bike } = await bikeWithChain(user.api);
	const main = page.getByRole('main');
	await page.goto('/rides');
	await page.getByRole('link', { name: 'Connect Intervals.icu' }).click();
	await page.getByRole('button', { name: 'Connect Intervals.icu' }).click();
	await page.getByRole('link', { name: 'Allow' }).click();

	// The bike of the same name is chosen, a retired one stays retired.
	await expect(main.getByLabel('Grinder', { exact: true })).toHaveValue(`bike:${bike.id}`);
	await expect(main.getByLabel('Trail bike', { exact: true })).toHaveValue('create');
	await expect(main.getByLabel('Old racer', { exact: true })).toHaveValue('create_retired');
	await expect(page.getByLabel('Rides without a bike')).toHaveValue(`bike:${bike.id}`);
	await main.getByLabel('Old racer', { exact: true }).selectOption('unassigned');
	await page.getByRole('button', { name: 'Bring in rides' }).click();

	await expect(connection(page)).toContainText('Sam Rider');
	await expect(connection(page)).toContainText('Synced just now', { timeout: 15_000 });
	await expect(connection(page)).toContainText('1 ride could not be read');
	const gear = page.getByRole('region', { name: 'Where rides go' });
	await expect(gear.getByRole('listitem').filter({ hasText: 'Old racer' })).toContainText(
		'No bike'
	);

	const bikes = ok(await user.api.GET('/v1/bikes', { params: { query: { status: 'all' } } })).items;
	expect(bikes.map((b) => b.name).sort()).toEqual(['Grinder', 'Trail bike']);
	const rides = ok(await user.api.GET('/v1/activities')).items;
	const trail = bikes.find((b) => b.name === 'Trail bike')?.id;
	expect(rides.map((r) => [r.name, r.bike_id])).toEqual([
		['Forest loop', bike.id],
		['Trail evening', trail],
		['Borrowed bike', bike.id]
	]);
});

test('says when access was denied or a link is stale', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more/intervals');
	await page.getByRole('button', { name: 'Connect Intervals.icu' }).click();
	await page.getByRole('link', { name: 'Deny' }).click();
	await expect(page.getByRole('alert')).toContainText('did not give access');

	await page.goto('/integrations/intervals/callback?code=a&state=b');
	await expect(page.getByRole('alert')).toContainText('Please connect again');
	await page.getByRole('link', { name: 'Try again' }).click();
	await expect(page.getByRole('button', { name: 'Connect Intervals.icu' })).toBeVisible();
});

test('connects with an API key and only takes rides from a day on', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more/intervals');
	await page.getByLabel('API key').fill('unknown');
	await page.getByRole('button', { name: 'Connect with key' }).click();
	await expect(page.getByRole('alert')).toContainText('does not know this API key');
	await page.getByLabel('API key').fill(crypto.randomUUID());
	await page.getByRole('button', { name: 'Connect with key' }).click();

	await page.getByRole('radio', { name: 'Only rides from a day on' }).check();
	await setDay(page, page.getByRole('button', { name: /^First day:/ }), '2026-02-01');
	await page.getByRole('button', { name: 'Bring in rides' }).click();
	await expect(page.getByRole('region', { name: 'Where rides go' })).toContainText('Feb 1');
	await expect(connection(page)).toContainText('Synced just now', { timeout: 15_000 });
	expect(ok(await user.api.GET('/v1/integrations/{provider}', provider)).history_from).toBe(
		'2026-02-01'
	);
});

test('syncs from the rides page and changes where rides go', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const key = await linked(user.api, bike.id);
	await atIntervals(key, { newRide: true });

	await page.goto('/rides');
	const main = page.getByRole('main');
	await expect(main.getByText('Forest loop').first()).toBeVisible();
	await main.getByRole('button', { name: 'Sync rides' }).click();
	await expect(page.getByText('Your rides are up to date')).toBeVisible({ timeout: 15_000 });
	await expect(main.getByText('Fresh ride').first()).toBeVisible();

	// The trail bike was left out so far; its ride waits for one.
	await page.goto('/more');
	await main.getByRole('link', { name: /Intervals\.icu.*Synced/ }).click();
	await expect(page.getByText('1 ride without a bike')).toBeVisible();
	await page.getByRole('button', { name: 'Change' }).click();
	await expect(main.getByLabel('Trail bike', { exact: true })).toHaveValue('unassigned');
	await main.getByLabel('Trail bike', { exact: true }).selectOption(`bike:${bike.id}`);
	await page.getByRole('button', { name: 'Save' }).click();
	await expect(page.getByText('1 ride without a bike')).toHaveCount(0);
	const rides = ok(await user.api.GET('/v1/activities')).items;
	expect(rides.find((r) => r.name === 'Trail evening')?.bike_id).toBe(bike.id);
	await expect(page.getByText('Your rides are up to date')).toBeVisible({ timeout: 15_000 });
});

test('asks to connect again once access was revoked', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const key = await linked(user.api, bike.id);
	await atIntervals(key, { revoked: true });

	await page.goto('/more/intervals');
	await page.getByRole('button', { name: 'Sync now' }).click();
	const alert = page.getByRole('alert').filter({ hasText: 'ended our access' });
	await expect(alert).toBeVisible({ timeout: 15_000 });
	await expect(page.getByRole('button', { name: 'Sync now' })).toHaveCount(0);

	// The same account again: the bikes stay matched.
	await atIntervals(key, {});
	await page.getByLabel('API key').fill(key);
	await page.getByRole('button', { name: 'Connect with key' }).click();
	await expect(alert).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Sync now' })).toBeVisible();
});

test('disconnects unless undone', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await linked(user.api, bike.id);
	const status = async () =>
		(await user.api.GET('/v1/integrations/{provider}', provider)).response.status;

	await page.goto('/more/intervals');
	await page.getByRole('button', { name: /^Disconnect/ }).click();
	await expect(page.getByRole('button', { name: 'Connect Intervals.icu' })).toBeVisible();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(connection(page)).toContainText('Sam Rider');
	expect(await status()).toBe(200);

	// Connecting again right away does not wait for the toast.
	await page.getByRole('button', { name: /^Disconnect/ }).click();
	await page.getByLabel('API key').fill(crypto.randomUUID());
	await page.getByRole('button', { name: 'Connect with key' }).click();
	await expect(page.getByRole('heading', { name: 'Match your bikes' })).toBeVisible();

	await page.getByRole('button', { name: /^Disconnect/ }).click();
	await expect.poll(status, { timeout: 15_000 }).toBe(404);
	expect(ok(await user.api.GET('/v1/activities')).items).toHaveLength(3);
});

test('opens in the pane beside the settings on wide screens', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'wide screens only');
	const { bike } = await bikeWithChain(user.api);
	await linked(user.api, bike.id);

	await page.goto('/more');
	const pane = page.getByRole('complementary', { name: 'Intervals.icu' });
	const settings = page.getByRole('heading', { name: 'Settings' });
	await page.getByRole('link', { name: /Intervals\.icu.*Synced/ }).click();
	await expect(pane.getByRole('button', { name: 'Sync now' })).toBeVisible();
	await expect(settings).toBeVisible();

	// Escape leaves the form first, then the pane.
	await pane.getByRole('button', { name: 'Change' }).click();
	await expect(pane.getByRole('heading', { name: 'Match your bikes' })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(pane.getByRole('button', { name: 'Change' })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
	await expect(page).toHaveURL('/more');
	await expect(settings).toBeVisible();
});
