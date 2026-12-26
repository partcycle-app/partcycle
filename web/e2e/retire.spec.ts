import { expect, ok, test } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('retires a sold bike with its parts and brings it back', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const main = page.getByRole('main');
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: 'More: Grinder' }).click();
	await page.getByRole('menuitem', { name: 'Retire bike' }).click();
	const sheet = page.getByRole('dialog', { name: 'Retire Grinder' });
	await expect(sheet.getByRole('radio', { name: 'Go with it' })).toBeChecked();
	await sheet.getByRole('button', { name: 'Retire' }).click();
	await expect(page.getByText('Grinder retired')).toBeVisible();
	await expect(main.getByText('No parts on this bike any more.')).toBeVisible();
	const part = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })
	);
	expect(part.retired_at).toBeTruthy();

	// It is at the end of the garage, also as the only bike.
	await page.goto('/');
	await expect(main.getByRole('heading', { name: 'Add your first bike' })).toBeVisible();
	await main.getByRole('link', { name: /Grinder/ }).click();
	await main.getByRole('button', { name: 'Bring back' }).click();
	await expect(page.getByText('Grinder is back')).toBeVisible();
	const back = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(back.retired_at ?? null).toBeNull();
	expect(back.components.map((c) => c.name)).toEqual(['Chain A']);
});

test('takes a bike apart, its parts go to stock', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: 'More: Grinder' }).click();
	await page.getByRole('menuitem', { name: 'Retire bike' }).click();
	const sheet = page.getByRole('dialog', { name: 'Retire Grinder' });
	await sheet.getByRole('radio', { name: 'Go to stock' }).click();
	await sheet.getByRole('button', { name: 'Retire' }).click();
	await expect(sheet).toHaveCount(0);
	const part = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })
	);
	expect(part.retired_at ?? null).toBeNull();
	expect(part.mount ?? null).toBeNull();

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(page.getByRole('main').getByText('Bring back')).toHaveCount(0);
	await expect(page.getByRole('main').getByText('Drivetrain').first()).toBeVisible();
	const back = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(back.components.map((c) => c.name)).toEqual(['Chain A']);
});

test('deletes a bike, but offers to retire one that was ridden', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: 'More: Grinder' }).click();
	await page.getByRole('menuitem', { name: 'Delete bike' }).click();
	const sheet = page.getByRole('dialog', { name: 'Delete Grinder' });
	await expect(sheet).toContainText('Its rides stay, without a bike.');
	await expect(sheet.getByRole('button', { name: 'Retire instead' })).toBeVisible();
	await sheet.getByRole('button', { name: 'Delete bike' }).click();
	await expect(page.getByText('Deleted Grinder')).toBeVisible();
	await expect(page).toHaveURL('/');
	expect(
		ok(await user.api.GET('/v1/bikes', { params: { query: { status: 'all' } } })).items
	).toEqual([]);
	const rides = ok(await user.api.GET('/v1/activities', { params: { query: {} } })).items;
	expect(rides.map((ride) => ride.bike_id ?? null)).toEqual([null]);
});

test('retires a spare part, takes it back and deletes it', async ({ page, user, isMobile }) => {
	const spare = ok(
		await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } })
	);
	const main = page.getByRole('main');
	await page.goto(`/parts/${spare.id}`);
	await main.getByRole('link', { name: 'Retire' }).click();
	await partForm(page, isMobile, 'Retire Chain B').getByRole('button', { name: 'Retire' }).click();
	await expect(page.getByText('Chain B retired')).toBeVisible();
	await main.getByRole('button', { name: 'Back in stock' }).click();
	await expect(page.getByText('Chain B is in stock')).toBeVisible();
	await expect(main.getByRole('link', { name: 'Mount on a bike' })).toBeVisible();

	if (isMobile) {
		await main.getByRole('link', { name: 'Delete part' }).click();
	} else {
		await main.getByRole('button', { name: 'More: Chain B' }).click();
		await page.getByRole('menuitem', { name: 'Delete part' }).click();
	}
	const sheet = partForm(page, isMobile, 'Delete Chain B');
	await expect(sheet.getByRole('button', { name: 'Delete part' })).toBeVisible();
	// Never used, so nothing speaks against it.
	await expect(sheet.getByText('Retire instead')).toHaveCount(0);
	await sheet.getByRole('button', { name: 'Delete part' }).click();
	await expect(page.getByText('Deleted Chain B')).toBeVisible();
	await expect(page).toHaveURL('/parts');
});

test('deletes a part in the pane of a wide screen', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'wide screens only');
	const { bike } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	const pane = page.getByRole('complementary');
	await pane.getByRole('link', { name: 'Delete part' }).click();
	await pane.getByRole('button', { name: 'Delete part' }).click();
	await expect(page.getByText('Deleted Chain A')).toBeVisible();
	await expect(pane).toHaveCount(0);
	expect(ok(await user.api.GET('/v1/components', { params: { query: {} } })).items).toEqual([]);
});
