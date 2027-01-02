import { expect, ok, test } from './support/fixtures.ts';
import { expectSaved, partForm } from './support/part-form.ts';
import { bikeWithChain } from './support/seed.ts';

test('renames a bike and sets its type', async ({ page, user }) => {
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Bike' } }));
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: 'More: Bike' }).click();
	await page.getByRole('menuitem', { name: 'Edit bike' }).click();

	const sheet = page.getByRole('dialog', { name: 'Edit Bike' });
	await sheet.getByLabel('Name').fill(' ');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toContainText('Give the bike a name.');
	await sheet.getByLabel('Name').fill('Spark');
	await sheet.getByText('Full suspension').click();
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(page.getByText('Spark saved')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Spark' })).toBeVisible();

	const saved = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(saved).toMatchObject({ name: 'Spark', bike_type: 'full_suspension' });
});

test('keeps the type while a rear shock is mounted', async ({ page, user }) => {
	const bike = ok(
		await user.api.POST('/v1/bikes', { body: { name: 'Spark', bike_type: 'full_suspension' } })
	);
	ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'Deluxe',
				type: 'rear_shock',
				mount: { parent_id: bike.id, slot: 'rear_shock', mounted_at: new Date().toISOString() }
			}
		})
	);
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: 'More: Spark' }).click();
	await page.getByRole('menuitem', { name: 'Edit bike' }).click();

	const sheet = page.getByRole('dialog', { name: 'Edit Spark' });
	await expect(sheet.getByRole('radio', { name: 'Full suspension' })).toBeChecked();
	await sheet.getByText('Hardtail').click();
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toContainText('Unmount it first');
});

test('keeps a name that was changed on another device meanwhile', async ({
	page,
	user,
	isMobile
}) => {
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('button', { name: `More: ${bike.name}` }).click();
	await page.getByRole('menuitem', { name: 'Edit bike' }).click();
	const params = { path: { id: bike.id } };
	ok(await user.api.PATCH('/v1/bikes/{id}', { params, body: { name: 'Renamed' } }));
	await page.getByRole('dialog').getByText('Full suspension').click();
	await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
	await expectSaved(page, 'Renamed saved', `/bikes/${bike.id}`);
	expect(ok(await user.api.GET('/v1/bikes/{id}', { params }))).toMatchObject({
		name: 'Renamed',
		bike_type: 'full_suspension'
	});

	await page.goto(`/parts/${chain.id}/edit`);
	const sheet = partForm(page, isMobile, /^Edit/);
	await expect(sheet).toBeVisible();
	const part = { path: { id: chain.id } };
	ok(await user.api.PATCH('/v1/components/{id}', { params: part, body: { name: 'Chain Z' } }));
	await sheet.getByLabel('Ridden before').fill('100');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(page.getByText('Chain Z saved')).toBeVisible();
});

test('has its forms in the pane of a wide screen', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'Phones have sheets.');
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	const pane = page.getByRole('complementary');
	const row = page.getByRole('row', { name: new RegExp(chain.name) });
	const edit = async () => {
		await page.getByRole('button', { name: `More: ${bike.name}` }).click();
		await page.getByRole('menuitem', { name: 'Edit bike' }).click();
	};
	const form = page.getByRole('dialog', { name: `Edit ${bike.name}` });

	// In the place of the part, which is out of reach until the way back.
	await expect(pane).toBeVisible();
	const place = await pane.boundingBox();
	await edit();
	await expect(form).toBeFocused();
	expect(await form.boundingBox()).toEqual(place);
	await expect(pane).toHaveCount(0);
	await form.getByRole('button', { name: 'Back' }).click();
	await expect(form).toHaveCount(0);
	await expect(pane).toBeVisible();

	// Escape closes the form only, and without a part the page makes room for it.
	await edit();
	await expect(form).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(form).toHaveCount(0);
	await expect(pane).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
	await edit();
	await expect
		.poll(async () => {
			const table = await page.getByRole('table').boundingBox();
			const at = await form.boundingBox();
			return table !== null && at !== null && table.x + table.width <= at.x;
		})
		.toBe(true);

	// The table stays in use: a part picked there takes the pane.
	await row.click();
	await expect(form).toHaveCount(0);
	await expect(pane.getByRole('heading', { name: chain.name })).toBeVisible();

	await edit();
	await form.getByLabel('Name').fill('Spark');
	await page.keyboard.press('Control+Enter');
	await expect(page.getByText('Spark saved')).toBeVisible();
	await expect(form).toHaveCount(0);
});
