import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('switches a rule to an own interval and back', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, template: 'chain_wax', starts_at: builtAt }
		})
	);
	const state = async () =>
		ok(await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } }));

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('button', { name: /^Wax Every 400 km, manufacturer/ }).click();
	const intervals = page.getByRole('radiogroup', { name: 'Interval for Wax' });
	await expect(intervals.getByRole('radio', { name: /Manufacturer/ })).toBeChecked();
	// Far from due there is nothing to push back.
	await expect(page.getByRole('link', { name: /Log wax/ })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Push back' })).toHaveCount(0);

	await intervals.getByRole('button', { name: /Your own/ }).click();
	const sheet = page.getByRole('dialog');
	await sheet.getByLabel('Distance, in km').fill('550');
	await sheet.getByRole('button', { name: 'Use 550 km' }).click();
	await expect(page.getByText('Wax now every 550 km')).toBeVisible();
	await expect(sheet).toHaveCount(0);
	await expect(intervals.getByRole('radio', { name: /Your own/ })).toBeChecked();
	expect((await state()).interval_distance).toBe(550_000);

	await intervals.getByRole('radio', { name: /Manufacturer/ }).check();
	await expect(page.getByText('Wax now every 400 km')).toBeVisible();
	expect((await state()).interval_source).toBe('manufacturer');
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(intervals.getByRole('radio', { name: /Your own/ })).toBeChecked();
	expect((await state()).interval_distance).toBe(550_000);
});

test('offers to push a due rule back on its card', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('link', { name: 'Push back' }).click();
	const sheet = page.getByRole('dialog');
	await expect(sheet.getByRole('radio', { name: 'Push back' })).toBeChecked();
	await sheet.getByRole('button', { name: /^Push back/ }).click();
	await expect(page.getByText(/Pushed back/)).toBeVisible();
});

test('offers the interval of the wax that was used', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, template: 'chain_wax', starts_at: builtAt }
		})
	);

	await page.goto(`/parts/${chain.id}/service?kind=wax`);
	const sheet = page.getByRole('dialog');
	await sheet.getByRole('radio', { name: 'Drip wax' }).click();
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(page.getByText('Logged wax')).toBeVisible();

	await expect(page.getByText('Silca recommends every 160 km for drip wax.')).toBeVisible();
	await page.getByRole('button', { name: 'Use 160 km' }).click();
	await expect(page.getByRole('button', { name: /^Wax Every 160 km, manufacturer/ })).toBeVisible();
	await expect(page.getByText(/Silca recommends/)).toHaveCount(0);

	// The same wax is preselected next time; a product brings its own maker's interval.
	await page.goto(`/parts/${chain.id}/service?kind=wax`);
	await expect(sheet.getByRole('radio', { name: 'Drip wax' })).toBeChecked();
	await expect(sheet.getByRole('button', { name: 'Product: Other drip wax' })).toBeVisible();
	await sheet.getByRole('radio', { name: 'Hot wax' }).click();
	const product = sheet.getByRole('button', { name: /^Product:/ });
	await product.click();
	const search = sheet.getByRole('searchbox', { name: 'Search brand or product' });
	await expect(search).toBeFocused();
	// Escape closes the list only.
	await search.press('Escape');
	await expect(search).toHaveCount(0);
	await expect(product).toBeFocused();
	await product.click();
	await search.fill('ultra ceramic');
	await expect(sheet.getByRole('list', { name: 'Products' }).getByRole('listitem')).toHaveText([
		'CeramicSpeed UFO Wax Ultra Endurance',
		'Other hot wax'
	]);
	await search.press('Enter');
	await expect(product).toHaveAccessibleName('Product: CeramicSpeed UFO Wax Ultra Endurance');
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(page.getByText('CeramicSpeed recommends every 500 km for hot wax.')).toBeVisible();

	await page.goto(`/parts/${chain.id}/service?kind=wax`);
	await expect(product).toHaveAccessibleName('Product: CeramicSpeed UFO Wax Ultra Endurance');
	// No figure from its maker, so no one else's either.
	await sheet.getByRole('radio', { name: 'Drip wax' }).click();
	await product.click();
	await sheet.getByRole('button', { name: 'Optimize Graphene Chain Wax' }).click();
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(page.getByRole('button', { name: /^Wax Every 160 km, manufacturer/ })).toBeVisible();
	await expect(page.getByText(/recommends every/)).toHaveCount(0);
});
