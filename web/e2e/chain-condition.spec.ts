import { expect, ok, test, type Api } from './support/fixtures.ts';
import { expectSaved, partForm } from './support/part-form.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

const question = 'How was the chain before?';

/** A chain with a Silca wax and 25 km on it, to be waxed every `interval` metres. */
async function waxedChain(api: Api, interval: number) {
	const { chain } = await bikeWithChain(api);
	const { items } = ok(
		await api.GET('/v1/catalog/items', {
			params: { query: { type: 'lubricant', q: 'Secret Chain Blend' } }
		})
	);
	ok(
		await api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'wax',
				performed_at: hoursAgo(10).toISOString(),
				product_id: items[0]?.id
			}
		})
	);
	const rule = ok(
		await api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: interval }
		})
	);
	await importRides(api, [{ name: 'Gravel', start: hoursAgo(4), minutes: 60, kmh: 25 }]);
	const latest = async () => {
		const params = { path: { id: chain.id } };
		return ok(await api.GET('/v1/components/{id}/services', { params })).items[0];
	};
	const status = async () =>
		ok(await api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })).status;
	return { chain, latest, status };
}

test('asks how the chain was once the wax is logged', async ({ page, user, isMobile }) => {
	const { chain, latest } = await waxedChain(user.api, 20_000);
	await page.goto(`/parts/${chain.id}`);
	// Due: three buttons, "Push back" is an icon.
	await expect(page.getByRole('button', { name: 'Sounds dry' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Push back' })).toBeVisible();
	await page.getByRole('link', { name: /^Log wax/ }).click();
	const sheet = partForm(page, isMobile);
	await sheet.getByRole('button', { name: 'Log wax' }).click();

	await expect(sheet.getByRole('heading', { name: 'Wax logged' })).toBeVisible();
	await expect(sheet.getByText(/After 2\d km on Silca Secret Chain Blend/)).toBeVisible();
	await expect(sheet.getByRole('button', { name: 'Skip' })).toBeVisible();
	await sheet.getByLabel('Ridden in the wet').check();
	await sheet.getByRole('group', { name: question }).getByRole('button', { name: /Noisy/ }).click();
	await expectSaved(page, 'Logged wax', `/parts/${chain.id}`);
	const history = page.getByRole('region', { name: 'History' });
	await expect(history.getByText('Before: noisy, wet')).toBeVisible();
	expect(await latest()).toMatchObject({ condition_before: 'noisy', wet_before: true });

	// Corrected later.
	const edit = isMobile
		? history.getByRole('button', { name: /Before/ })
		: history.getByRole('button', { name: /^Edit: Waxed/ }).first();
	await edit.click();
	const correct = page.getByRole('dialog', { name: 'Edit service of Chain A' });
	await correct.getByRole('radio', { name: 'Still smooth' }).click();
	await correct.getByLabel('Ridden in the wet').uncheck();
	await correct.getByRole('button', { name: 'Save' }).click();
	await expect(history.getByText('Before: still smooth')).toBeVisible();
});

test('leaves the question open when it is skipped or left', async ({ page, user, isMobile }) => {
	const { chain, latest } = await waxedChain(user.api, 20_000);
	const sheet = partForm(page, isMobile);
	const log = async (): Promise<void> => {
		await page.getByRole('link', { name: /^Log wax/ }).click();
		await sheet.getByRole('button', { name: 'Log wax' }).click();
		await expect(sheet.getByText(question)).toBeVisible();
	};
	await page.goto(`/parts/${chain.id}`);
	await log();
	await sheet.getByRole('button', { name: 'Skip' }).click();
	await expectSaved(page, 'Logged wax', `/parts/${chain.id}`);
	await expect(sheet.getByText(question)).toHaveCount(0);

	// Just waxed, its card is closed.
	await page.getByRole('button', { name: /^Wax/ }).click();
	await log();
	await page.keyboard.press('Escape');
	await expectSaved(page, 'Logged wax', `/parts/${chain.id}`);
	await expect(sheet.getByText(question)).toHaveCount(0);
	// Undo takes back the waxing.
	const before = (await latest())?.id;
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect.poll(async () => (await latest())?.id).not.toBe(before);
	expect((await latest())?.condition_before).toBeNull();
});

test('a chain that sounds dry is due at once', async ({ page, user, isMobile }) => {
	const { chain, latest, status } = await waxedChain(user.api, 400_000);
	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('button', { name: /^Wax/ }).click();
	await expect(page.getByRole('link', { name: 'Push back' })).toHaveCount(0);
	const dry = page.getByRole('button', { name: 'Sounds dry', exact: true });
	await dry.click();
	await expect(page.getByText(/^Noted at 2\d km$/)).toBeVisible();
	await expect(page.getByText(/^Noted at 2\d km, /)).toBeVisible();
	await expect(page.getByRole('button', { name: /Wax Chain A .*Sounds dry/ })).toBeVisible();
	await expect(dry).toHaveCount(0);
	await expect(page.getByRole('link', { name: 'Push back' })).toHaveCount(0);
	expect((await status()).due).toBe(true);

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(dry).toBeVisible();
	expect((await status()).due).toBe(false);

	await dry.click();
	await expect(page.getByText(/^Noted at 2\d km, /)).toBeVisible();
	await page.getByRole('link', { name: /^Log wax/ }).click();
	const sheet = partForm(page, isMobile);
	await sheet.getByRole('button', { name: 'Log wax' }).click();
	await expect(sheet.getByText(/You noted this at 2\d km/)).toBeVisible();
	await expect(sheet.getByRole('button', { name: /Getting dry/ })).toHaveAttribute(
		'aria-pressed',
		'true'
	);
	await sheet.getByRole('button', { name: 'Done' }).click();
	await expectSaved(page, 'Logged wax', `/parts/${chain.id}`);
	expect((await latest())?.condition_before).toBe('getting_dry');
	expect((await status()).due).toBe(false);
});
