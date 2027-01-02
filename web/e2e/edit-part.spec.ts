import { expect, ok, test } from './support/fixtures.ts';
import { expectSaved, partForm } from './support/part-form.ts';
import { setDay } from './support/pick-day.ts';
import { bikeWithChain, dayInput, hoursAgo, importRides } from './support/seed.ts';

test('corrects the model, the day and what a part had ridden before', async ({
	page,
	user,
	isMobile
}) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [
		{ name: 'Last week', start: hoursAgo(24 * 7), minutes: 60, kmh: 20 }
	]);
	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('link', { name: 'Edit part' }).click();

	const sheet = partForm(page, isMobile, 'Edit Chain A');
	await sheet.getByLabel('Name').fill('Chain B');
	await sheet.getByLabel('Brand', { exact: true }).fill('Homemade');
	await sheet.getByLabel('Model', { exact: true }).fill('12');
	await setDay(
		page,
		sheet.getByRole('button', { name: /^Mounted on:/ }),
		dayInput(hoursAgo(24 * 30))
	);
	await sheet.getByLabel('Ridden before').fill('300');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet.getByRole('button', { name: 'Save' })).toHaveCount(0);
	await expect(page.getByText('Chain B saved')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Chain B' })).toBeVisible();

	const saved = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })
	);
	expect(saved).toMatchObject({ name: 'Chain B', brand: 'Homemade', model: '12' });
	expect(Math.round(saved.usage.distance / 1000)).toBe(320);
});

test('goes by brand and model without a name of its own', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	const path = { id: chain.id };
	ok(await user.api.PATCH('/v1/components/{id}', { params: { path }, body: { name: 'Chain' } }));
	const sheet = partForm(page, isMobile, /^Edit/);
	const name = sheet.getByLabel('Name');
	const brand = sheet.getByLabel('Brand', { exact: true });
	const model = sheet.getByLabel('Model', { exact: true });
	const save = async (called: string) => {
		await sheet.getByRole('button', { name: 'Save' }).click();
		await expectSaved(page, `${called} saved`, `/parts/${chain.id}`);
		await expect(page.getByRole('heading', { name: called, exact: true })).toBeVisible();
	};

	await page.goto(`/parts/${chain.id}/edit`);
	await expect(name).toHaveValue('');
	await expect(name).toHaveAttribute('placeholder', 'Chain');
	await brand.fill('Homemade');
	await expect(name).toHaveAttribute('placeholder', 'Homemade');
	await model.fill('12');
	await expect(name).toHaveAttribute('placeholder', 'Homemade 12');
	await save('Homemade 12');

	// A name of its own stays, whatever the model.
	await page.goto(`/parts/${chain.id}/edit`);
	await expect(name).toHaveValue('');
	await name.fill('Race day');
	await model.fill('11');
	await save('Race day');

	await page.goto(`/parts/${chain.id}/edit`);
	await brand.fill('');
	await model.fill('');
	// Leaving the field closes its list, which covers the button.
	await name.fill('');
	await save('Chain');
});

test('moves a swap, but not before the old part went on', async ({ page, user, isMobile }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const fresh = ok(
		await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } })
	);
	const old = ok(
		await user.api.PATCH('/v1/mounts/{id}', {
			params: { path: { id: chain.mount?.id ?? '' } },
			body: { mounted_at: hoursAgo(24 * 20).toISOString() }
		})
	);
	expect(old.parent_id).toBe(bike.id);
	ok(
		await user.api.POST('/v1/components/{id}/replace', {
			params: { path: { id: chain.id } },
			body: { replacement_id: fresh.id, at: hoursAgo(1).toISOString() }
		})
	);

	await page.goto(`/parts/${fresh.id}`);
	await page.getByRole('link', { name: 'Edit part' }).click();
	const sheet = partForm(page, isMobile, 'Edit Chain B');
	await setDay(
		page,
		sheet.getByRole('button', { name: /^Mounted on:/ }),
		dayInput(hoursAgo(24 * 40))
	);
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toContainText('The part it replaced was mounted after that day.');
	await setDay(
		page,
		sheet.getByRole('button', { name: /^Mounted on:/ }),
		dayInput(hoursAgo(24 * 10))
	);
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(page.getByText('Chain B saved')).toBeVisible();

	const mounts = ok(
		await user.api.GET('/v1/components/{id}/mounts', { params: { path: { id: chain.id } } })
	).items;
	const now = ok(await user.api.GET('/v1/components/{id}', { params: { path: { id: fresh.id } } }));
	expect(mounts[0]?.unmounted_at).toBe(now.mount?.mounted_at);
});

test('sets when a part was last serviced, for its reminders', async ({ page, user, isMobile }) => {
	const { chain } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, template: 'chain_wax' }
		})
	);
	const status = async () =>
		ok(await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })).status;

	// The second time corrects that service instead of adding one.
	for (const days of [10, 20]) {
		const day = dayInput(hoursAgo(24 * days));
		await page.goto(`/parts/${chain.id}/edit`);
		const sheet = partForm(page, isMobile, 'Edit Chain A');
		await setDay(page, sheet.getByRole('button', { name: /^Wax:/ }), day);
		await sheet.getByRole('button', { name: 'Save' }).click();
		await expectSaved(page, 'Chain A saved', `/parts/${chain.id}`);
		expect(dayInput(new Date((await status()).counted_from))).toBe(day);
	}
	const services = ok(
		await user.api.GET('/v1/components/{id}/services', { params: { path: { id: chain.id } } })
	).items;
	expect(services).toHaveLength(1);
});

test('moves the parts that came with a wheel along', async ({ page, user, isMobile }) => {
	const bike = ok(await user.api.POST('/v1/bikes', { body: { name: 'Grinder' } }));
	const add = async (type: 'rear_wheel' | 'tire' | 'cassette', parent: string, days: number) =>
		ok(
			await user.api.POST('/v1/components', {
				body: {
					name: type,
					type,
					mount: {
						parent_id: parent,
						slot: type,
						mounted_at:
							hoursAgo(24 * days)
								.toISOString()
								.slice(0, 10) + 'T00:00:00Z'
					}
				}
			})
		);
	const wheel = await add('rear_wheel', bike.id, 10);
	const tire = await add('tire', wheel.id, 10);
	const cassette = await add('cassette', wheel.id, 5);

	await page.goto(`/parts/${tire.id}/edit`);
	await expect(page.getByLabel('Mounted on')).toBeVisible();
	await expect(page.getByText('Parts that came with it')).toHaveCount(0);

	await page.goto(`/parts/${wheel.id}/edit`);
	const sheet = partForm(page, isMobile, /^Edit/);
	await expect(sheet).toContainText('Parts that came with it get the same day.');
	const day = dayInput(hoursAgo(24 * 40));
	await setDay(page, sheet.getByRole('button', { name: /^Mounted on:/ }), day);
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expectSaved(page, 'rear_wheel saved', `/parts/${wheel.id}`);

	const moved = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: tire.id } } })
	);
	expect(dayInput(new Date(moved.mount?.mounted_at ?? ''))).toBe(day);

	// The tyre stays on when the wheel is newer: its rides before that count.
	const older = dayInput(hoursAgo(24 * 60));
	await page.goto(`/parts/${tire.id}/edit`);
	const before = page.getByLabel(/^On Grinder before the/);
	await expect(before).toHaveCount(0);
	await setDay(page, page.getByRole('button', { name: /^Mounted on:/ }), older);
	await expect(before).toBeChecked();
	await page.getByRole('button', { name: 'Save' }).click();
	await expectSaved(page, 'tire saved', `/parts/${tire.id}`);
	const changed = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: tire.id } } })
	);
	expect(dayInput(new Date(changed.mount?.on_bike_since ?? ''))).toBe(older);
	expect(changed.mount?.mounted_at).toBe(moved.mount?.mounted_at);

	// Its history shows the one day, and so does the form.
	await page.goto(`/parts/${tire.id}`);
	await expect(page.getByText('Mounted on Grinder')).toHaveCount(1);
	await expect(page.getByText('Mounted on rear_wheel')).toHaveCount(0);
	await expect(page.getByText(/^Unmounted/)).toHaveCount(0);
	await page.goto(`/parts/${tire.id}/edit`);
	const shown = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' });
	await expect(page.getByLabel('Mounted on')).toContainText(
		shown.format(new Date(`${older}T00:00`))
	);
	await expect(before).toBeChecked();

	// Not on the bike then, but on the wheel: one mount again.
	await before.uncheck();
	await page.getByRole('button', { name: 'Save' }).click();
	await expectSaved(page, 'tire saved', `/parts/${tire.id}`);
	const onWheel = ok(
		await user.api.GET('/v1/components/{id}', { params: { path: { id: tire.id } } })
	);
	expect(onWheel.mount?.on_bike_since).toBeNull();
	expect(dayInput(new Date(onWheel.mount?.mounted_at ?? ''))).toBe(older);

	const mounted = async (id: string) =>
		ok(await user.api.GET('/v1/components/{id}', { params: { path: { id } } })).mount?.mounted_at;
	expect(await mounted(cassette.id)).toBe(cassette.mount?.mounted_at);
});

test('Escape closes the calendar and leaves the form open', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('link', { name: 'Edit part' }).click();
	await page.getByRole('button', { name: /^Mounted on:/ }).click();
	const calendar = page.getByRole('group', { name: 'Mounted on' });
	await expect(calendar).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(calendar).toHaveCount(0);
	await expect(page.getByLabel('Ridden before')).toBeVisible();
});
