import { expect, ok, test } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { setMoment } from './support/pick-day.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('swaps the chain for a spare from stock', async ({ page, user, isMobile }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const spare = ok(
		await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } })
	);

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('link', { name: 'Swap', exact: true }).click();
	const sheet = partForm(page, isMobile);
	await sheet.getByRole('radio', { name: /Chain B/ }).check();
	await sheet.getByRole('button', { name: 'Swap', exact: true }).click();
	await expect(page.getByText('Swapped to Chain B')).toBeVisible();

	const mounted = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: spare.id } } })
	);
	expect(mounted.mount?.parent_id).toBe(bike.id);
	const old = ok(await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } }));
	expect(old.mount).toBeNull();
	expect(old.retired_at).toBeNull();
});

test('says why a part cannot come off before it was mounted', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);

	await page.goto(`/parts/${chain.id}/unmount`);
	const sheet = page.getByRole('dialog', { name: /^Unmount/ });
	await setMoment(page, sheet.getByRole('button', { name: /^Date:/ }), '2020-01-01T10:00');
	await sheet.getByRole('button', { name: 'Unmount', exact: true }).click();
	await expect(sheet.getByRole('alert')).toHaveText(
		'The part was mounted after that date. Pick a later one.'
	);
});

test('unmounts a wheel together with its tire', async ({ page, user, isMobile }) => {
	const { bike, builtAt } = await bikeWithChain(user.api);
	const wheel = ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'Rear wheel',
				type: 'rear_wheel',
				mount: { parent_id: bike.id, slot: 'rear_wheel', mounted_at: builtAt }
			}
		})
	);
	const tire = ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'Rear tire',
				type: 'tire',
				mount: { parent_id: wheel.id, slot: 'tire', mounted_at: builtAt }
			}
		})
	);

	await page.goto(`/parts/${wheel.id}`);
	await page.getByRole('link', { name: 'Unmount', exact: true }).click();
	const sheet = partForm(page, isMobile);
	await expect(sheet).toContainText('Rear tire');
	await sheet.getByRole('button', { name: 'Unmount', exact: true }).click();
	await expect(page.getByRole('status')).toContainText(/Rear wheel/);

	const off = ok(await user.api.GET('/v1/components/{id}', { params: { path: { id: wheel.id } } }));
	expect(off.mount).toBeNull();
	// The tire stays on the wheel.
	const still = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: tire.id } } })
	);
	expect(still.mount?.parent_id).toBe(wheel.id);
});

test('pushes a due rule back after checking the part', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/parts/${chain.id}/service`);
	const sheet = page.getByRole('dialog');
	await sheet.getByRole('radio', { name: 'Push back' }).check();
	await sheet.getByRole('radiogroup', { name: 'Push back by' }).getByRole('radio').first().check();
	await sheet.getByRole('button', { name: 'Push back' }).click();
	await expect(page.getByText(/Pushed back/)).toBeVisible();

	const state = ok(
		await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })
	);
	expect(state.status.deferred.count).toBe(1);
	expect(state.status.due).toBe(false);
});

test('switches waxing to the interval based on ZFC', async ({ page, user }) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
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
	ok(
		await user.api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'wax',
				performed_at: hoursAgo(2).toISOString(),
				product_id: waxes.items[0]?.id
			}
		})
	);

	await page.goto(`/parts/${chain.id}`);
	const main = page.getByRole('main');
	await main.getByRole('button', { name: /Our recommendation Every 300 km/ }).click();
	await expect(main.getByText('We recommend every 650 km for hot wax.')).toBeVisible();
	await main.getByRole('radio', { name: /^Manufacturer/ }).check();
	await expect(main.getByText('For this product')).toBeVisible();
	// Whose work it is based on shows once it is chosen.
	await expect(main.getByText(/ZFC/)).toHaveCount(0);
	await main.getByRole('radio', { name: /^Our recommendation/ }).check();
	await expect(main.getByRole('button', { name: /Our recommendation Every 650 km/ })).toBeVisible();
	await expect(main.getByText('For this product, based on ZFC')).toBeVisible();
	await expect(main.getByRole('link', { name: /zerofrictioncycling/ })).toBeVisible();
});

/** What opens the form for a reminder: a link to its sheet on phones, a button where it opens in the pane. */
const opener = (isMobile: boolean) => (isMobile ? 'link' : 'button');

test('sets up a reminder from the parts of a bike', async ({ page, user, isMobile }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const rules = async () => ok(await user.api.GET('/v1/service-rules')).items;
	await page.goto(`/bikes/${bike.id}`);
	const main = page.getByRole('main');
	if (isMobile) {
		await main.getByRole('button', { name: /Drivetrain.*1 without a reminder/ }).click();
		await expect(main.getByText('Chain, no reminder')).toBeVisible();
	}
	const setUp = main.getByRole(opener(isMobile), { name: 'Set up reminder for Chain A' });
	await setUp.click();
	// Whose interval counts is asked for first.
	const form = partForm(page, isMobile, 'Set up reminder for Chain A');
	await expect(form.getByRole('radio', { name: 'Wax' })).toBeChecked();
	await expect(form.getByRole('radio', { name: /^Our recommendation/ })).toBeChecked();
	expect(await rules()).toEqual([]);
	await form.getByRole('radio', { name: /^Your own/ }).check();
	await form.getByRole('radio', { name: /^Our recommendation/ }).check();
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(page.getByText('Reminder set up: wax every 300 km')).toBeVisible();
	if (isMobile) {
		// The group is still open.
		await expect(main.getByRole('link', { name: /^Chain A/ })).toBeVisible();
	}
	await expect(setUp).toHaveCount(0);
	expect(await rules()).toMatchObject([{ component_id: chain.id, kind: 'wax' }]);

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(setUp).toBeVisible();
	expect(await rules()).toEqual([]);
});

test('sets up a reminder for a part without a suggestion', async ({ page, user, isMobile }) => {
	const part = ok(
		await user.api.POST('/v1/components', { body: { name: 'GXP', type: 'bottom_bracket' } })
	);
	const rules = async () => ok(await user.api.GET('/v1/service-rules')).items;
	await page.goto(`/parts/${part.id}`);
	const main = page.getByRole('main');
	await expect(main.getByRole(opener(isMobile), { name: /^Set up reminder/ })).toHaveCount(0);

	await expect(main.getByText('No reminder yet')).toBeVisible();
	await expect(main.getByText('Another reminder')).toHaveCount(0);
	const add = main.getByRole(opener(isMobile), { name: 'Add reminder, GXP' });
	await add.click();
	const form = partForm(page, isMobile, 'Set up reminder for GXP');
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(form.getByText('Enter a number above zero.')).toBeVisible();
	await form.getByRole('radio', { name: 'Replace' }).click();
	await form.getByLabel('Distance, in km').fill('8000');
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(page.getByText('Reminder set up: replace every 8,000 km')).toBeVisible();
	await expect(main.getByRole('button', { name: /Your own Every 8,000 km/ })).toBeVisible();
	expect(await rules()).toMatchObject([
		{ component_id: part.id, kind: 'replace', interval_source: 'own' }
	]);

	// Another service can still get one, not the same again.
	await expect(main.getByText('Another reminder')).toBeVisible();
	await add.click();
	await expect(form.getByRole('radio', { name: 'Check' })).toBeVisible();
	await expect(form.getByRole('radio', { name: 'Replace' })).toHaveCount(0);
});

test('asks for the interval at every "Set up"', async ({ page, user, isMobile }) => {
	const wheel = ok(
		await user.api.POST('/v1/components', {
			body: { name: 'Spare wheel', type: 'front_wheel', brand: 'DT Swiss' }
		})
	);
	const rules = async () =>
		ok(await user.api.GET('/v1/service-rules')).items.map((r) => [r.kind, r.interval_source]);
	const main = page.getByRole('main');

	// In the list of all parts.
	await page.goto('/parts');
	await main.getByRole(opener(isMobile), { name: 'Set up reminder for Spare wheel' }).click();
	const form = partForm(page, isMobile, 'Set up reminder for Spare wheel');
	await expect(form.getByRole('radio', { name: 'Truing' })).toBeChecked();
	await form.getByRole('radio', { name: /^Your own/ }).check();
	await form.getByLabel('Distance, in km').fill('2500');
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(page.getByText('Reminder set up: truing every 2,500 km')).toBeVisible();
	await expect(
		main.getByRole(opener(isMobile), { name: 'Set up reminder for Spare wheel' })
	).toHaveCount(0);
	expect(await rules()).toEqual([['truing', 'own']]);

	// On the page of the part, with the service that was clicked.
	await page.goto(`/parts/${wheel.id}`);
	await main
		.getByRole(opener(isMobile), { name: 'Set up reminder: Hub service, Spare wheel' })
		.click();
	await expect(form.getByRole('radio', { name: 'Hub service' })).toBeChecked();
	await form.getByRole('radio', { name: /^Manufacturer/ }).check();
	await form.getByRole('button', { name: 'Set up reminder' }).click();
	await expect(page.getByText(/^Reminder set up: hub service every/)).toBeVisible();
	await expect(main.getByText('Suggested')).toHaveCount(0);
	expect((await rules()).sort()).toEqual([
		['hub_service', 'manufacturer'],
		['truing', 'own']
	]);
});
