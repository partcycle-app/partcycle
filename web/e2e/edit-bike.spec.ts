import { expect, ok, test } from './support/fixtures.ts';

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
