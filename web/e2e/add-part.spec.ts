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
		await expect(form.getByLabel('Brand', { exact: true })).toHaveValue('KMC');
		await expect(form.getByLabel('Model', { exact: true })).toHaveValue('X12');
	} else {
		await main.getByRole('button', { name: 'Add part' }).click();
		await expect(form.getByLabel('Kind of part')).toHaveValue('Chain');
		await form.getByLabel('Brand', { exact: true }).fill('kmc');
		await form.getByLabel('Model', { exact: true }).fill('x12');
	}
	await form.getByLabel('Name', { exact: true }).fill('Chain C');
	await form.getByLabel('Already ridden').fill('12');
	await expect(form.getByRole('radio', { name: /Stock/ })).toBeChecked();
	await expect(form.getByRole('radio', { name: /Grinder/ })).toBeVisible();
	// A reminder has a page of its own: one service, and whose interval it uses.
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await expect(form.getByRole('heading', { name: 'Add reminder' })).toBeVisible();
	await expect(form.getByRole('radio', { name: 'Wax', exact: true })).toBeChecked();
	// The maker of the chain says nothing about waxing.
	await expect(form.getByRole('radio', { name: /^Our recommendation/ })).toBeChecked();
	await expect(form.getByText('General value')).toBeVisible();
	await expect(form.getByRole('radio', { name: /^Manufacturer/ })).toHaveCount(0);
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await expect(
		form.getByRole('button', { name: /^Wax Our recommendation Every 300 km/ })
	).toBeVisible();
	// The form is as it was, and Escape leads back to it, too.
	await expect(form.getByLabel('Name', { exact: true })).toHaveValue('Chain C');
	await form.getByRole('button', { name: 'Add another reminder' }).click();
	// A waxed chain takes no lube.
	await expect(form.getByRole('radio', { name: 'Clean' })).toBeChecked();
	await expect(form.getByRole('radio', { name: 'Lube' })).toHaveCount(0);
	await page.keyboard.press('Escape');
	await form.getByRole('button', { name: 'Add another reminder' }).click();
	await form.getByRole('radio', { name: 'Replace' }).click();
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await expect(form.getByText('Enter a number above zero.')).toBeVisible();
	await form.getByLabel('Distance, in km').fill('4000');
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await expect(
		form.getByRole('button', { name: /^Replace Your own Every 4,000 km/ })
	).toBeVisible();
	await form.getByRole('button', { name: 'Add another reminder' }).click();
	await form.getByLabel('Distance, in km').fill('500');
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await form.getByRole('button', { name: 'Remove reminder: Clean' }).click();
	await form.getByRole('button', { name: 'Add to stock' }).click();
	await expect(page.getByText('Chain C is in stock')).toBeVisible();

	const added = ok(await user.api.GET('/v1/components', allParts)).items.find(
		(part) => part.name === 'Chain C'
	);
	expect(added).toMatchObject({ brand: 'KMC', model: 'X12', initial_distance: 12_000 });
	expect(added?.catalog_item_id).toBeTruthy();
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.every((rule) => rule.component_id === added?.id)).toBe(true);
	expect(rules.map((rule) => [rule.kind, rule.interval_source, rule.interval_distance])).toEqual(
		expect.arrayContaining([
			['wax', 'partcycle', 300_000],
			['replace', 'own', 4_000_000]
		])
	);
	expect(rules).toHaveLength(2);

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
		await main.getByRole('link', { name: /^Chain A/ }).click();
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

test('adds parts from the header of a bike, only to that bike', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'phones add parts from the free spots');
	const { bike } = await bikeWithChain(user.api);
	ok(await user.api.POST('/v1/bikes', { body: { name: 'Other bike', bike_type: 'road' } }));
	ok(await user.api.POST('/v1/components', { body: { name: 'Spare pads', type: 'pads' } }));
	await page.goto(`/bikes/${bike.id}`);
	const main = page.getByRole('main');
	const form = page.getByRole('complementary');
	const kind = form.getByLabel('Kind of part');

	// Starts with a part the bike is missing; a cassette needs a rear wheel first.
	await main.getByRole('button', { name: 'Add part', exact: true }).click();
	await expect(form.getByRole('heading', { name: 'Add part' })).toBeVisible();
	await expect(kind).not.toHaveValue('Chain');
	await expect(kind.getByRole('option', { name: 'Chain', exact: true })).toHaveCount(1);
	await expect(kind.getByRole('option', { name: 'Cassette' })).toHaveCount(0);

	// Two spots to choose from, none on the other bike; a spare from stock comes first.
	await kind.selectOption('Brake pads');
	await expect(form.getByRole('radio', { name: /Spare pads/ })).toBeChecked();
	await expect(form.getByRole('radio', { name: /^Grinder, front/ })).toBeChecked();
	await expect(form.getByRole('radio', { name: /Other bike|Mount it later/ })).toHaveCount(0);
	await form.getByRole('radio', { name: /^Grinder, rear/ }).click();
	await form.getByRole('button', { name: 'Mount on Grinder' }).click();
	await expect(page.getByText('Spare pads mounted on Grinder')).toBeVisible();

	// One spot only: nothing to choose, and the old chain comes off.
	await main.getByRole('button', { name: 'Add part', exact: true }).click();
	await kind.selectOption('Chain');
	await expect(form.getByText('Where does it go?')).toHaveCount(0);
	await expect(form.getByText('Chain A goes to')).toBeVisible();
	await form.getByLabel('Name', { exact: true }).fill('Chain B');
	await form.getByRole('button', { name: 'Add to Grinder' }).click();
	await expect(page.getByText('Chain B mounted on Grinder')).toBeVisible();
	await expect(main.getByRole('link', { name: 'Chain B' })).toBeVisible();

	const now = ok(await user.api.GET('/v1/bikes/{id}', { params: { path: { id: bike.id } } }));
	expect(now.components.map((part) => [part.name, part.mount?.slot]).sort()).toEqual([
		['Chain B', 'chain'],
		['Spare pads', 'pads_rear']
	]);
});

test('the address of "Add part" opens the form beside the table', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'a page of its own on phones');
	const { bike } = await bikeWithChain(user.api);
	const form = page.getByRole('complementary');

	await page.goto('/parts/new?type=chain&brand=KMC&model=X12');
	await expect(form.getByRole('heading', { name: 'Add chain' })).toBeVisible();
	await expect(form.getByLabel('Brand', { exact: true })).toHaveValue('KMC');
	await expect(form.getByLabel('Model', { exact: true })).toHaveValue('X12');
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

test('sets up a reminder with the interval of the maker or our own', async ({
	page,
	user,
	isMobile
}) => {
	await page.goto('/parts/new?type=rear_wheel');
	const form = page.getByRole(isMobile ? 'main' : 'complementary');
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await form.getByRole('radio', { name: 'Hub service' }).click();
	// No brand, no maker to ask.
	await expect(form.getByRole('radio', { name: /^Manufacturer/ })).toHaveCount(0);
	await page.keyboard.press('Escape');
	const brand = form.getByLabel('Brand', { exact: true });
	await brand.fill('dt-swiss');
	await form.getByLabel('Model', { exact: true }).fill('ARC 1400');
	await form.getByRole('button', { name: 'Add reminder' }).click();
	await form.getByRole('radio', { name: 'Hub service' }).click();
	await expect(form.getByRole('radio', { name: /^Our recommendation/ })).toBeChecked();
	await form.getByRole('radio', { name: /^Manufacturer/ }).check();
	if (isMobile) {
		// The browser's way back leads to the form, not out of it.
		await page.goBack();
		await expect(form.getByRole('heading', { name: 'Add rear wheel' })).toBeVisible();
		await form.getByRole('button', { name: 'Add reminder' }).click();
		await form.getByRole('radio', { name: 'Hub service' }).click();
		await form.getByRole('radio', { name: /^Manufacturer/ }).check();
	}
	await form.getByRole('button', { name: 'Add reminder' }).click();
	// Tapped again, it can be changed.
	await form.getByRole('button', { name: /^Hub service Manufacturer Every 1 year/ }).click();
	await expect(form.getByRole('radio', { name: /^Manufacturer/ })).toBeChecked();
	await form.getByRole('button', { name: 'Change reminder' }).click();
	// With another brand its interval is off the table.
	await brand.fill('Halo');
	await expect(
		form.getByRole('button', { name: /^Hub service Our recommendation Every 10,000 km/ })
	).toBeVisible();
	await brand.fill('DT Swiss');
	await form.getByRole('button', { name: 'Add to stock' }).click();
	await expect(page.getByText('DT Swiss ARC 1400 is in stock')).toBeVisible();
	expect(ok(await user.api.GET('/v1/service-rules')).items).toMatchObject([
		{ kind: 'hub_service', interval_source: 'manufacturer', interval_days: 365 }
	]);
});
