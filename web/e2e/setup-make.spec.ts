import { expect, ok, test } from './support/fixtures.ts';
import { pick, remindMe } from './support/remind-me.ts';

test('takes brand and model in the line of the part on wide screens', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'Phones have a sheet for it.');
	await page.goto('/bikes/new');
	await page.getByLabel('Name').fill('Grinder');
	const cell = (part: string) =>
		page.getByRole('button', { name: `Brand and model, ${part}:`, exact: false });
	const fields = (part: string) => page.getByRole('group', { name: `Brand and model, ${part}` });
	const field = (part: string, name: 'Brand' | 'Model') =>
		fields(part).getByLabel(name, { exact: true });

	// With the keys only: brand, then the models of that brand.
	await expect(cell('Chain')).toHaveText('12-speed chain');
	await cell('Chain').click();
	await expect(field('Chain', 'Brand')).toBeFocused();
	await field('Chain', 'Model').fill('');
	await field('Chain', 'Brand').fill('sra');
	await expect(page.getByRole('option')).toHaveText(['SRAM']);
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('Enter');
	await expect(field('Chain', 'Brand')).toHaveValue('SRAM');
	await expect(field('Chain', 'Model')).toBeFocused();
	await page.keyboard.type('gx eagle');
	await page.keyboard.press('ArrowDown');
	await page.keyboard.press('Enter');
	await expect(field('Chain', 'Model')).toHaveValue(/^GX Eagle/);

	// Tab goes on with the next part, and back.
	await page.keyboard.press('Tab');
	await expect(field('Bottom bracket', 'Brand')).toBeFocused();
	await expect(cell('Chain')).toContainText('SRAM GX Eagle');
	await page.keyboard.press('Shift+Tab');
	await expect(field('Chain', 'Model')).toBeFocused();
	await page.keyboard.press('Tab');
	await page.keyboard.type('Chris King');
	await page.keyboard.press('Enter');
	await expect(cell('Bottom bracket')).toBeFocused();
	await expect(cell('Bottom bracket')).toHaveText('Chris King');

	// The other side offers the same. Any text counts.
	await cell('Rear tire').click();
	await page.keyboard.type('Continental');
	await page.keyboard.press('Tab');
	// The tires for this kind of bike first.
	await expect(page.getByRole('option').first()).toHaveText(
		/^\s*Terra Adventure\s*Gravel, tubeless\s*$/
	);
	await page.keyboard.type('Terra Speed');
	await page.getByLabel('Name').click();
	await expect(cell('Rear tire')).toHaveText('Continental Terra Speed');
	await cell('Front tire').click();
	await page.getByRole('option', { name: 'Same as rear tire' }).click();
	await page.keyboard.press('Escape');
	await page.keyboard.press('Escape');
	await expect(cell('Front tire')).toHaveText('Continental Terra Speed');

	// With the brand comes its maker's interval.
	const wheel = remindMe(page, 'Rear wheel');
	await cell('Rear wheel').click();
	await page.keyboard.type('Halo');
	await page.getByLabel('Name').click();
	await wheel.button.click();
	await wheel.list.getByRole('checkbox', { name: /^Truing/ }).check();
	await wheel.list.getByRole('button', { name: 'Done' }).click();

	await page.keyboard.press('Control+Enter');
	await expect(page.getByText('Grinder added')).toBeVisible();
	const parts = ok(await user.api.GET('/v1/components')).items;
	const chain = parts.find((p) => p.type === 'chain');
	expect(chain).toMatchObject({ brand: 'SRAM' });
	expect(chain?.catalog_item_id).toBeTruthy();
	expect(parts.filter((p) => p.type === 'tire').map((p) => p.name)).toEqual([
		'Continental Terra Speed',
		'Continental Terra Speed'
	]);
	expect(parts.find((p) => p.type === 'bottom_bracket')).toMatchObject({
		name: 'Chris King',
		brand: 'Chris King',
		model: null
	});
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => [r.kind, r.interval_source])).toEqual([['truing', 'manufacturer']]);
});

test('takes brand and model part by part on a phone', async ({ page, user, isMobile }) => {
	test.skip(!isMobile, 'Wide screens have fields in the line of the part.');
	await page.goto('/bikes/new');
	const next = page.getByRole('button', { name: 'Continue' });
	await page.getByText('MTB hardtail').click();
	await next.click();
	await page.getByLabel('Name').fill('Trail');
	const line = (part: string) =>
		page.getByRole('button', { name: `Brand and model, ${part}:`, exact: false });
	const sheet = (part: string) =>
		page.getByRole('dialog', { name: `Brand and model of ${part}`, exact: true });

	// A tap on the part does not untick it.
	await line('Rear tire').click();
	await sheet('Rear tire').getByLabel('Brand', { exact: true }).fill('Maxxis');
	await sheet('Rear tire').getByRole('option', { name: 'Maxxis' }).click();
	const model = sheet('Rear tire').getByLabel('Model', { exact: true });
	await model.click();
	await expect(sheet('Rear tire').getByRole('option').first()).toHaveText(
		/^\s*Aggressor\s*MTB, tubeless\s*$/
	);
	await model.fill('Rekon');
	await sheet('Rear tire').getByRole('button', { name: 'Next: Freehub' }).click();
	const brand = sheet('Freehub').getByLabel('Brand', { exact: true });
	await expect(brand).toHaveValue('');
	await brand.fill('Shimano');
	await sheet('Freehub').getByRole('button', { name: 'Done' }).click();
	await expect(line('Freehub')).toBeFocused();
	await expect(line('Freehub')).toContainText('Shimano');
	await expect(line('Rear tire')).toContainText('Maxxis Rekon');
	await expect(page.getByRole('checkbox', { name: 'Rear tire' })).toBeChecked();

	await line('Front tire').click();
	await sheet('Front tire')
		.getByRole('button', { name: /Same as rear tire/ })
		.click();
	await expect(sheet('Front tire').getByLabel('Model', { exact: true })).toHaveValue('Rekon');
	await sheet('Front tire').getByRole('button', { name: 'Done' }).click();

	// The fork's maker counts once the brand is known.
	await line('Fork').click();
	await sheet('Fork').getByLabel('Brand', { exact: true }).fill('RockShox');
	await sheet('Fork').getByRole('button', { name: 'Done' }).click();
	await next.click();
	await pick(page, isMobile, 'Service lower legs every 50 h', 'Fork');
	await page.getByRole('button', { name: /^Add bike/ }).click();
	await expect(page.getByText('Trail added')).toBeVisible();

	const parts = ok(await user.api.GET('/v1/components')).items;
	expect(parts.filter((p) => p.type === 'tire').map((p) => p.name)).toEqual([
		'Maxxis Rekon',
		'Maxxis Rekon'
	]);
	expect(parts.find((p) => p.type === 'freehub')).toMatchObject({ name: 'Shimano' });
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => [r.kind, r.interval_source])).toEqual([
		['lower_leg_service', 'manufacturer']
	]);
});
