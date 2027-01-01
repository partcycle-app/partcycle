import { expect, ok, test } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('switches a rule to an own interval and back', async ({ page, user, isMobile }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, template: 'chain_wax', starts_at: builtAt }
		})
	);
	const state = async () =>
		ok(await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } }));

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('button', { name: /^Wax Our recommendation Every 300 km/ }).click();
	const intervals = page.getByRole('radiogroup', { name: 'Interval for Wax' });
	await expect(intervals.getByRole('radio', { name: /Our recommendation/ })).toBeChecked();
	// Far from due there is nothing to push back.
	await expect(page.getByRole('link', { name: /Log wax/ })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Push back' })).toHaveCount(0);

	await intervals.getByRole('button', { name: /Your own/ }).click();
	const sheet = partForm(page, isMobile);
	await sheet.getByLabel('Distance, in km').fill('550');
	await sheet.getByRole('button', { name: 'Use 550 km' }).click();
	await expect(page.getByText('Wax now every 550 km')).toBeVisible();
	await expect(sheet.getByLabel('Distance, in km')).toHaveCount(0);
	if (!isMobile) {
		// The pane comes back with its cards closed.
		await page.getByRole('button', { name: /^Wax Your own Every 550 km/ }).click();
	}
	await expect(intervals.getByRole('radio', { name: /Your own/ })).toBeChecked();
	expect((await state()).interval_distance).toBe(550_000);

	await intervals.getByRole('radio', { name: /Our recommendation/ }).check();
	await expect(page.getByText('Wax now every 300 km')).toBeVisible();
	expect((await state()).interval_source).toBe('partcycle');
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(intervals.getByRole('radio', { name: /Your own/ })).toBeChecked();
	expect((await state()).interval_distance).toBe(550_000);
});

test('offers to push a due rule back on its card', async ({ page, user, isMobile }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('link', { name: 'Push back' }).click();
	const sheet = partForm(page, isMobile);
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

	await expect(page.getByText('We recommend every 160 km for drip wax.')).toBeVisible();
	await page.getByRole('button', { name: 'Use 160 km' }).click();
	await expect(
		page.getByRole('button', { name: /^Wax Our recommendation Every 160 km/ })
	).toBeVisible();
	await expect(page.getByText(/We recommend/)).toHaveCount(0);

	// The same wax is preselected next time; a product brings its own interval.
	await page.goto(`/parts/${chain.id}/service?kind=wax`);
	await expect(sheet.getByRole('radio', { name: 'Drip wax' })).toBeChecked();
	const product = sheet.getByRole('combobox', { name: 'Product' });
	const results = sheet.getByRole('option');
	await expect(product).toHaveValue('Other drip wax');
	await sheet.getByRole('radio', { name: 'Hot wax' }).click();
	await expect(product).toHaveValue('Other hot wax');
	// The field itself is the search. Escape closes the list only.
	await product.click();
	await expect(product).toHaveValue('');
	await page.keyboard.type('silca');
	await expect(results).toHaveText(['Silca Secret Chain Blend', 'Other hot wax']);
	await page.keyboard.press('Escape');
	await expect(results).toHaveCount(0);
	await expect(product).toHaveValue('Other hot wax');
	// With the keys only.
	await page.keyboard.press('ArrowDown');
	await page.keyboard.type('ceramic');
	await expect(results).toHaveCount(3);
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('Enter');
	await expect(results).toHaveCount(0);
	await expect(product).toHaveValue('CeramicSpeed UFO Wax Ultra Endurance');
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(page.getByText('We recommend every 650 km for hot wax.')).toBeVisible();

	await page.goto(`/parts/${chain.id}/service?kind=wax`);
	await expect(product).toHaveValue('CeramicSpeed UFO Wax Ultra Endurance');
	// No figure from its maker, so ours for any drip wax.
	await sheet.getByRole('radio', { name: 'Drip wax' }).click();
	await product.click();
	await results.filter({ hasText: 'Optimize Graphene Chain Wax' }).click();
	await expect(results).toHaveCount(0);
	await expect(product).toHaveValue('Optimize Graphene Chain Wax');
	await expect(product).not.toBeFocused();
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(
		page.getByRole('button', { name: /^Wax Our recommendation Every 160 km/ })
	).toBeVisible();
	await expect(page.getByText(/recommend every/)).toHaveCount(0);
});

test('says which wax is on the chain until it is lubed', async ({ page, user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, template: 'chain_wax', starts_at: builtAt }
		})
	);
	const waxes = ok(
		await user.api.GET('/v1/catalog/items', {
			params: { query: { type: 'lubricant', q: 'UFO Wax Ultra' } }
		})
	);
	const service = async (kind: 'wax' | 'lube', hours: number, product_id?: string) =>
		ok(
			await user.api.POST('/v1/services', {
				body: {
					component_id: chain.id,
					kind,
					performed_at: hoursAgo(hours).toISOString(),
					product_id
				}
			})
		);
	const main = page.getByRole('main');
	const wax = 'CeramicSpeed UFO Wax Ultra Endurance';

	await service('wax', 3, waxes.items[0]?.id);
	await page.goto(`/parts/${chain.id}`);
	const onChain = main.getByText(`On the chain: ${wax}, since`);
	const card = main.getByRole('button', { name: /^Wax Our recommendation/ });
	await expect(card).toBeVisible();
	await expect(onChain).toHaveCount(0);
	await card.click();
	await expect(onChain).toBeVisible();
	const history = main.getByRole('region', { name: 'History' });
	await expect(history.getByText(wax)).toBeVisible();

	await page.goto(`/bikes/${bike.id}/log`);
	await expect(main.getByText(wax).first()).toBeVisible();

	await service('lube', 1);
	await page.goto(`/parts/${chain.id}`);
	await expect(history.getByText('Lubed')).toBeVisible();
	await expect(history.getByText(wax)).toBeVisible();
	await card.click();
	await expect(main.getByText('On the chain:')).toHaveCount(0);
});

test('asks which sealant went into a tire, and says so on the open card', async ({
	page,
	user
}) => {
	const { bike, builtAt } = await bikeWithChain(user.api);
	const mounted = async (type: 'rear_wheel' | 'tire', parent: string) =>
		ok(
			await user.api.POST('/v1/components', {
				body: { name: type, type, mount: { parent_id: parent, slot: type, mounted_at: builtAt } }
			})
		);
	const tire = await mounted('tire', (await mounted('rear_wheel', bike.id)).id);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: tire.id, template: 'tire_sealant', starts_at: builtAt }
		})
	);

	// The catalog has no sealants yet: a lubricant stands in for one.
	const [item] = ok(
		await user.api.GET('/v1/catalog/items', {
			params: { query: { type: 'lubricant', q: 'Secret Chain Blend' } }
		})
	).items;
	const sealant = { ...item, type: 'sealant', subtype: null, brand: 'Acme', model: 'Milk' };
	await page.route('**/v1/catalog/items?type=sealant*', (route) =>
		route.fulfill({
			json: { items: [sealant], next_cursor: null },
			headers: {
				'access-control-allow-origin': route.request().headers().origin ?? '*',
				'access-control-allow-credentials': 'true'
			}
		})
	);

	await page.goto(`/parts/${tire.id}/service?kind=sealant_refresh`);
	const sheet = page.getByRole('dialog');
	await sheet.getByRole('combobox', { name: 'Product' }).click();
	await sheet.getByRole('option', { name: 'Acme Milk' }).click();
	await sheet.getByRole('button', { name: /^Log/ }).click();
	await expect(sheet).toHaveCount(0);

	const main = page.getByRole('main');
	const inTire = main.getByText('In the tire: Acme Milk, since');
	await expect(main.getByRole('region', { name: 'History' }).getByText('Acme Milk')).toBeVisible();
	await expect(inTire).toHaveCount(0);
	await main.getByRole('button', { name: /^Top up sealant/ }).click();
	await expect(inTire).toBeVisible();
});

test('removes a reminder, with Undo, and keeps the history', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: 550_000, starts_at: builtAt }
		})
	);
	ok(
		await user.api.POST('/v1/services', {
			body: { component_id: chain.id, kind: 'wax', performed_at: hoursAgo(3).toISOString() }
		})
	);
	const rules = async () => ok(await user.api.GET('/v1/service-rules')).items;
	const before = await rules();

	await page.goto(`/parts/${chain.id}`);
	const main = page.getByRole('main');
	const card = page.getByRole('button', { name: /^Wax Your own Every 550 km/ });
	const setUp = page.getByLabel('Set up reminder: Wax, Chain A');
	const remove = page.getByRole('button', { name: 'Remove reminder: Wax Chain A' });
	await expect(remove).toHaveCount(0);
	await card.click();
	await remove.click();
	await expect(page.getByText('Reminder removed: wax')).toBeVisible();
	await expect(card).toHaveCount(0);
	await expect(setUp).toBeVisible();

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(card).toBeVisible();
	await expect(setUp).toHaveCount(0);
	expect(await rules()).toEqual(before);

	// Leaving the page does not bring it back.
	await card.click();
	await remove.click();
	await expect(card).toHaveCount(0);
	await page.reload();
	await expect(setUp).toBeVisible();
	await expect(card).toHaveCount(0);
	await expect(main.getByRole('region', { name: 'History' }).getByText('Waxed')).toBeVisible();

	// A new one counts from the last wax.
	const again = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: 300_000 }
		})
	);
	expect(again.id).not.toBe(rule.id);
	expect(again.status.last_service_id).toBe(before[0]?.status.last_service_id);
});

test('sets a reminder up again while the removed one still has its Undo', async ({
	page,
	user,
	isMobile
}) => {
	const { chain } = await bikeWithChain(user.api);
	const old = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: 550_000 }
		})
	);

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('button', { name: /^Wax Your own Every 550 km/ }).click();
	await page.getByRole('button', { name: 'Remove reminder: Wax Chain A' }).click();
	await page.getByLabel('Set up reminder: Wax, Chain A').click();
	const form = partForm(page, isMobile, 'Set up reminder for Chain A');
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(page.getByText(/^Reminder set up: wax/)).toBeVisible();
	const now = ok(await user.api.GET('/v1/service-rules')).items;
	expect(now).toHaveLength(1);
	expect(now[0]?.id).not.toBe(old.id);
});
