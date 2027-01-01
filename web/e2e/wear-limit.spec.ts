import { expect, ok, test, type Api } from './support/fixtures.ts';
import { partForm } from './support/part-form.ts';
import { bikeWithChain, hoursAgo } from './support/seed.ts';

/** A chain whose maker gives a limit of its own, measured past our recommendation. */
async function measuredChain(api: Api) {
	const { chain } = await bikeWithChain(api);
	const models = ok(
		await api.GET('/v1/catalog/items', { params: { query: { type: 'chain', q: 'GX Eagle' } } })
	);
	const model = models.items.find((item) => item.model === 'GX Eagle');
	ok(
		await api.PATCH('/v1/components/{id}', {
			params: { path: { id: chain.id } },
			body: { catalog_item_id: model?.id ?? null }
		})
	);
	ok(
		await api.POST('/v1/measurements', {
			body: {
				component_id: chain.id,
				kind: 'chain_elongation',
				value: 0.52,
				measured_at: hoursAgo(2).toISOString()
			}
		})
	);
	return chain;
}

test('switches between the wear limits of a chain', async ({ page, user, isMobile }) => {
	const chain = await measuredChain(user.api);
	const wear = async () =>
		ok(await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } })).wear[0];

	await page.goto(`/parts/${chain.id}`);
	await page.getByRole('button', { name: /^Elongation Manufacturer Limit 0.80 %/ }).click();
	const limits = page.getByRole('radiogroup', { name: 'Limit for elongation' });
	await expect(limits.getByRole('radio', { name: /Manufacturer/ })).toBeChecked();
	await expect(page.getByRole('link', { name: 'Source: support.sram.com' })).toBeVisible();

	// Past our limit: worn at once.
	await limits.getByRole('radio', { name: /Our recommendation/ }).check();
	await expect(page.getByText('Limit now 0.50 %')).toBeVisible();
	await expect(page.getByRole('button', { name: /Replace Chain A/ })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Swap chain' })).toBeVisible();
	expect((await wear())?.worn).toBe(true);
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(page.getByRole('button', { name: /Replace Chain A/ })).toHaveCount(0);
	expect((await wear())?.limit_source).toBe('manufacturer');

	const card = page.getByRole('button', { name: /^Elongation Manufacturer/ });
	if ((await card.getAttribute('aria-expanded')) === 'false') {
		await card.click();
	}
	await limits.getByRole('button', { name: /Your own/ }).click();
	const sheet = partForm(page, isMobile);
	await sheet.getByLabel('Limit, in %').fill('0,65');
	await sheet.getByRole('button', { name: 'Use 0.65 %' }).click();
	await expect(page.getByText('Limit now 0.65 %')).toBeVisible();
	await expect(sheet.getByLabel('Limit, in %')).toHaveCount(0);
	await expect(page.getByRole('button', { name: /^Elongation Your own/ })).toBeVisible();
	expect((await wear())?.limit).toBe(0.65);
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(card).toBeVisible();
	expect((await wear())?.limits.map((limit) => limit.source)).toEqual([
		'manufacturer',
		'partcycle'
	]);
});

test('says which checker the limit of the maker asks for', async ({ page, user }) => {
	const chain = await measuredChain(user.api);
	const hint = page.getByText("SRAM's limit of 0.80 % only holds with a checker SRAM approves.");
	await page.goto(`/parts/${chain.id}/service?kind=measure`);
	await expect(hint).toBeVisible();
	await expect(page.getByRole('link', { name: 'See approved checkers' })).toBeVisible();

	ok(
		await user.api.PATCH('/v1/components/{id}/wear-limits/{kind}', {
			params: { path: { id: chain.id, kind: 'chain_elongation' } },
			body: { source: 'partcycle' }
		})
	);
	await page.goto(`/parts/${chain.id}/service?kind=measure`);
	await expect(page.getByRole('textbox', { name: /^Elongation/ })).toBeVisible();
	await expect(hint).toHaveCount(0);
});
