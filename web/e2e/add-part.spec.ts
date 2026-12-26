import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

const allParts = { params: { query: { limit: 200 } } };

test('adds a chain to stock and mounts it from there', async ({ page, user, isMobile }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto('/parts');
	const main = page.getByRole('main');
	const form = isMobile ? main : page.getByRole('complementary');

	if (isMobile) {
		await main.getByRole('link', { name: 'Add part' }).click();
		// The catalog knows what kind of part a model is.
		await page.getByRole('searchbox', { name: 'Search brand or model' }).fill('kmc x12');
		await main.getByRole('link', { name: /^KMC X12 Chain/ }).click();
		await expect(form.getByLabel('Brand and model')).toHaveValue('KMC X12');
	} else {
		await main.getByRole('button', { name: 'Add part' }).click();
		await expect(form.getByLabel('Kind of part')).toHaveValue('Chain');
		await form.getByLabel('Brand and model').fill('kmc x12');
	}
	await form.getByLabel('Name', { exact: true }).fill('Chain C');
	await form.getByLabel('Already ridden').fill('12');
	await expect(form.getByRole('radio', { name: /Stock/ })).toBeChecked();
	await expect(form.getByRole('radio', { name: /Grinder/ })).toBeVisible();
	// Nothing is set up unless it is switched on.
	await expect(form.getByRole('switch', { checked: true })).toHaveCount(0);
	// Waxing as suggested, lubing with an interval of its own.
	await form.getByRole('switch', { name: 'Wax' }).click();
	const wax = form.getByRole('group', { name: 'Wax' });
	await expect(wax.getByLabel('Distance, in km')).toHaveValue('400');
	await form.getByRole('switch', { name: 'Lube' }).click();
	await form.getByRole('button', { name: 'Add to stock' }).click();
	const lube = form.getByRole('group', { name: 'Lube' });
	await expect(lube.getByText('Enter a number above zero.')).toBeVisible();
	await lube.getByLabel('Distance, in km').fill('150');
	await form.getByRole('button', { name: 'Add to stock' }).click();
	await expect(page.getByText('Chain C is in stock')).toBeVisible();

	const added = ok(await user.api.GET('/v1/components', allParts)).items.find(
		(part) => part.name === 'Chain C'
	);
	expect(added).toMatchObject({ brand: 'KMC', model: 'X12', initial_distance: 12_000 });
	expect(added?.catalog_item_id).toBeTruthy();
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.every((rule) => rule.component_id === added?.id)).toBe(true);
	expect(rules).toHaveLength(2);
	expect(rules.find((rule) => rule.kind === 'wax')?.interval_source).toBe('manufacturer');
	expect(rules.find((rule) => rule.kind === 'lube')).toMatchObject({
		interval_source: 'own',
		interval_distance: 150_000
	});

	if (isMobile) {
		await main.getByRole('link', { name: /Chain C/ }).click();
		await main.getByRole('link', { name: 'Mount on a bike' }).click();
	} else {
		// The new part is selected; M mounts it.
		await expect(form.getByRole('heading', { name: 'Chain C' })).toBeVisible();
		await page.keyboard.press('m');
	}
	const sheet = page.getByRole(isMobile ? 'dialog' : 'complementary');
	await expect(sheet.getByRole('radio', { name: /Grinder/ })).toBeChecked();
	await sheet.getByRole('radio', { name: 'Retired' }).click();
	await sheet.getByRole('button', { name: 'Mount on Grinder' }).click();
	await expect(page.getByText('Chain C mounted on Grinder')).toBeVisible();

	const mounted = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(mounted.components.map((part) => part.name)).toEqual(['Chain C']);
	const old = ok(await user.api.GET('/v1/components/{id}', { params: { path: { id: chain.id } } }));
	expect(old.retired_at).toBeTruthy();
});

test('fills a free spot and swaps in a new part without asking for the bike', async ({
	page,
	user,
	isMobile
}) => {
	const { bike } = await bikeWithChain(user.api);
	ok(await user.api.POST('/v1/bikes', { body: { name: 'Other bike', bike_type: 'road' } }));
	ok(await user.api.POST('/v1/components', { body: { name: 'Spare pads', type: 'pads' } }));
	await page.goto(`/bikes/${bike.id}`);
	const main = page.getByRole('main');
	const form = isMobile ? main : page.getByRole('complementary');

	if (isMobile) {
		await main.getByRole('button', { name: /Brakes/ }).click();
		await main.getByRole('link', { name: /Brake pads, front/ }).click();
	} else {
		await main.getByRole('button', { name: 'Add Brake pads, front' }).click();
	}
	// A spare from stock comes first; the bike is settled.
	await expect(form.getByText('Grinder, front')).toBeVisible();
	await expect(form.getByRole('radio', { name: /Spare pads/ })).toBeChecked();
	await expect(form.getByRole('radio', { name: /Other bike|Grinder|Stock Mount/ })).toHaveCount(0);
	await form.getByRole('button', { name: 'Mount on Grinder' }).click();
	await expect(page.getByText('Spare pads mounted on Grinder')).toBeVisible();
	await expect(page).toHaveURL(new RegExp(`/bikes/${bike.id}`));

	// Nothing in stock for the chain: the swap leads to a new one in its place.
	if (isMobile) {
		await main.getByRole('button', { name: /Drivetrain/ }).click();
		await main.getByRole('link', { name: /Chain A/ }).click();
		await main.getByRole('link', { name: 'Swap' }).click();
		await page.getByRole('dialog').getByRole('link', { name: 'Add a new chain' }).click();
	} else {
		await main.getByRole('link', { name: 'Chain A' }).click();
		await page.keyboard.press('s');
		await form.getByRole('link', { name: 'Add a new chain' }).click();
	}
	await expect(form.getByText('Where does it go?')).toHaveCount(0);
	await form.getByLabel('Name', { exact: true }).fill('Chain B');
	await expect(form.getByText('Chain A goes to')).toBeVisible();
	await form.getByRole('button', { name: 'Add to Grinder' }).click();
	await expect(page.getByText('Chain B mounted on Grinder')).toBeVisible();

	const now = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(now.components.map((part) => part.name).sort()).toEqual(['Chain B', 'Spare pads']);
	const parts = ok(await user.api.GET('/v1/components', allParts)).items;
	expect(parts.find((part) => part.name === 'Chain A')?.mount ?? null).toBeNull();
});

test('the address of "Add part" opens the form beside the table', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'a page of its own on phones');
	const { bike } = await bikeWithChain(user.api);
	const form = page.getByRole('complementary');

	await page.goto('/parts/new?type=chain&model=KMC%20X12');
	await expect(form.getByRole('heading', { name: 'Add chain' })).toBeVisible();
	await expect(form.getByLabel('Brand and model')).toHaveValue('KMC X12');
	await expect(page.getByRole('main').getByRole('button', { name: 'Add part' })).toBeVisible();
	await expect(page).toHaveURL(/\/parts$/);
	await page.keyboard.press('Escape');
	await expect(form).toHaveCount(0);

	// For a spot on a bike it does not ask where the part goes.
	await page.goto(`/parts/new?type=pads&parent=${bike.id}&slot=pads_front`);
	await expect(form.getByText('Grinder, front')).toBeVisible();
	await expect(form.getByText('Where does it go?')).toHaveCount(0);
	await form.getByRole('button', { name: 'Add to Grinder' }).click();
	await expect(page.getByText('mounted on Grinder')).toBeVisible();
	await expect(page.getByRole('radio', { name: 'Mounted' })).toBeChecked();
});
