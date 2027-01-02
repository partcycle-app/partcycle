import { expect, ok, test } from './support/fixtures.ts';
import { setMoment } from './support/pick-day.ts';
import { bikeWithChain, hoursAgo } from './support/seed.ts';

/** `date` as a `datetime-local` input takes it. */
function momentInput(date: Date): string {
	const local = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
	return local.toISOString().slice(0, 16);
}

test('a service with a wrong date is corrected from the history of its part', async ({
	page,
	user,
	isMobile
}) => {
	const { chain } = await bikeWithChain(user.api);
	const service = ok(
		await user.api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'lube',
				performed_at: hoursAgo(20).toISOString(),
				notes: 'Muddy'
			}
		})
	);
	const saved = async () =>
		ok(await user.api.GET('/v1/services/{id}', { params: { path: { id: service.id } } }));

	await page.goto(`/parts/${chain.id}`);
	const history = page.getByRole('region', { name: 'History' });
	// The day it was mounted is corrected with the part.
	const edit = isMobile
		? history.getByRole('button')
		: history.getByRole('button', { name: /^Edit/ });
	await expect(edit).toHaveCount(1);
	await edit.click();
	const sheet = page.getByRole('dialog', { name: 'Edit service of Chain A' });

	// The last minute of today; the calendar has no day after it.
	const today = momentInput(new Date()).slice(0, 10);
	const date = sheet.getByRole('button', { name: /^Date:/ });
	await setMoment(page, date, `${today}T23:59`);
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet.getByRole('alert')).toContainText('still to come');

	const right = momentInput(hoursAgo(24 * 40));
	await setMoment(page, sheet.getByRole('button', { name: /^Date:/ }), right);
	await sheet.getByLabel('Note').fill('');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(page.getByText('Service saved')).toBeVisible();
	expect(momentInput(new Date((await saved()).performed_at))).toBe(right);
	expect((await saved()).notes).toBeNull();

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect.poll(async () => (await saved()).performed_at).toBe(service.performed_at);
	expect((await saved()).notes).toBe('Muddy');
});

test('a service on the bike itself is corrected from the log', async ({ page, user, isMobile }) => {
	const { bike } = await bikeWithChain(user.api);
	const service = ok(
		await user.api.POST('/v1/services', {
			body: { component_id: bike.id, kind: 'clean', performed_at: hoursAgo(20).toISOString() }
		})
	);

	await page.goto(`/bikes/${bike.id}/log`);
	if (isMobile) {
		await page.getByRole('button', { name: /Cleaned/ }).click();
	} else {
		await page.getByRole('row', { name: /Cleaned/ }).click();
		await page.getByRole('button', { name: 'Edit entry' }).click();
	}
	const sheet = page.getByRole('dialog', { name: `Edit service of ${bike.name}` });
	const right = momentInput(hoursAgo(50));
	await setMoment(page, sheet.getByRole('button', { name: /^Date:/ }), right);
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toHaveCount(0);
	const saved = ok(
		await user.api.GET('/v1/services/{id}', { params: { path: { id: service.id } } })
	);
	expect(momentInput(new Date(saved.performed_at))).toBe(right);
});

test('a service is corrected from the history in the pane', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'The pane is on wide screens');
	const { bike, chain } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/services', {
			body: { component_id: chain.id, kind: 'lube', performed_at: hoursAgo(20).toISOString() }
		})
	);

	await page.goto(`/bikes/${bike.id}?part=${chain.id}`);
	const pane = page.getByRole('complementary');
	await pane.getByRole('button', { name: /^Lubed/ }).click();
	const sheet = page.getByRole('dialog', { name: 'Edit service of Chain A' });
	await expect(sheet).toBeVisible();
	await sheet.getByLabel('Note').fill('Muddy');
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(pane.getByRole('button', { name: /^Lubed/ })).toBeVisible();
});

test('the wax of an old service is corrected, and back with Undo', async ({
	page,
	user,
	isMobile
}) => {
	const { chain } = await bikeWithChain(user.api);
	const { items } = ok(
		await user.api.GET('/v1/catalog/items', {
			params: { query: { type: 'lubricant', q: 'UFO Wax Ultra' } }
		})
	);
	const ufo = 'CeramicSpeed UFO Wax Ultra Endurance';
	const service = ok(
		await user.api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'wax',
				performed_at: hoursAgo(20).toISOString(),
				product_id: items[0]?.id
			}
		})
	);
	const saved = async () =>
		ok(await user.api.GET('/v1/services/{id}', { params: { path: { id: service.id } } }));

	await page.goto(`/parts/${chain.id}`);
	const history = page.getByRole('region', { name: 'History' });
	await expect(history.getByText(ufo)).toBeVisible();
	await (
		isMobile ? history.getByRole('button') : history.getByRole('button', { name: /^Edit/ })
	).click();
	const sheet = page.getByRole('dialog', { name: 'Edit service of Chain A' });
	const product = sheet.getByRole('combobox', { name: 'Product' });
	await expect(sheet.getByRole('radio', { name: 'Hot wax' })).toBeChecked();
	await expect(product).toHaveValue(ufo);

	// The other form offers its own waxes; back on the first, its wax is back.
	await sheet.getByRole('radio', { name: 'Drip wax' }).click();
	await expect(product).toHaveValue('Other drip wax');
	await sheet.getByRole('radio', { name: 'Hot wax' }).click();
	await expect(product).toHaveValue(ufo);

	await product.click();
	await page.keyboard.type('silca');
	await sheet.getByRole('option', { name: 'Silca Secret Chain Blend' }).click();
	await sheet.getByRole('button', { name: 'Save' }).click();
	await expect(sheet).toHaveCount(0);
	await expect(history.getByText('Silca Secret Chain Blend')).toBeVisible();
	expect((await saved()).performed_at).toBe(service.performed_at);

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(history.getByText(ufo)).toBeVisible();
	expect((await saved()).product_id).toBe(items[0]?.id);
});
