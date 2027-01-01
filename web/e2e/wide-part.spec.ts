import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(isMobile, 'The part page has a pane on wide screens only.');
});

test('an example stands in for the curve until something is measured', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/parts/${chain.id}`);
	const curve = page.getByRole('region', { name: 'Elongation' });
	const pane = page.getByRole('complementary');
	await expect(curve).toContainText('Measure to show the diagram');
	await expect(curve.getByRole('img')).toHaveCount(0);

	await curve.getByRole('link', { name: 'Measure' }).click();
	await expect(page).toHaveURL(new RegExp(`/parts/${chain.id}$`));
	await pane.getByLabel('Elongation').fill('0.25');
	await pane.getByRole('button', { name: 'Log measurement' }).click();

	await expect(curve.getByRole('img', { name: /0\.25 % at 25 km/ })).toBeVisible();
	await expect(curve).toContainText('Worn at about 50 km, 30 km from now');
	await expect(curve).not.toContainText('Measure to show the diagram');

	// Read with the arrow keys, and with the mouse while it is over the curve.
	const reader = curve.getByRole('slider', { name: 'Read the diagram' });
	await reader.focus();
	await expect(reader).toHaveAttribute('aria-valuetext', /^25 km, Grinder, Elongation 0\.25 %/);
	await page.keyboard.press('ArrowRight');
	await expect(reader).toContainText('About 50 km');
	await expect(reader).toContainText('Limit of 0.50 % reached');
	await page.keyboard.press('Escape');
	await expect(reader).not.toContainText('km');
	await reader.hover();
	await expect(reader).toContainText('25 km');
	await page.mouse.move(0, 0);
	await expect(reader).not.toContainText('km');

	await expect(page.getByRole('row', { name: /Measured elongation 0\.25 %/ })).toContainText(
		/Grinder\s*25 km/
	);
});

test('swaps and unmounts in the pane, with keys', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await page.goto(`/parts/${chain.id}`);
	const pane = page.getByRole('complementary');
	await expect(pane.getByRole('heading', { name: 'Service' })).toBeVisible();

	await page.keyboard.press('s');
	await expect(pane.getByRole('heading', { name: 'Swap chain' })).toBeVisible();
	await page.keyboard.press('Escape');
	await pane.getByRole('link', { name: 'Unmount' }).click();
	await pane.getByRole('button', { name: 'Unmount' }).click();
	await expect(page.getByText('In stock since')).toBeVisible();
	await expect(pane.getByRole('link', { name: 'Mount on a bike' })).toBeVisible();
	await expect(page.getByRole('row', { name: /Unmounted from Grinder/ })).toBeVisible();
});

test('filters the history and deletes an entry, with Undo', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'lube',
				performed_at: hoursAgo(2).toISOString(),
				notes: 'Muddy'
			}
		})
	);
	await page.goto(`/parts/${chain.id}`);
	const history = page.getByRole('region', { name: 'History' });
	const lubed = history.getByRole('row', { name: /Lubed/ });
	await expect(lubed).toContainText('Muddy');

	await history.getByRole('radio', { name: 'Mounted' }).click();
	await expect(lubed).toHaveCount(0);
	await expect(history.getByRole('row', { name: /Mounted on Grinder/ })).toBeVisible();
	await history.getByRole('radio', { name: 'All' }).click();

	await lubed.hover();
	await lubed.getByRole('button', { name: /^Delete/ }).click();
	await expect(lubed).toHaveCount(0);
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(lubed).toBeVisible();
});

test('a wheel shows what is on it', async ({ page, user }) => {
	const { bike, builtAt } = await bikeWithChain(user.api);
	const mounted = async (name: string, type: 'rear_wheel' | 'tire', parent: string) =>
		ok(
			await user.api.POST('/v1/components', {
				body: { name, type, mount: { parent_id: parent, slot: type, mounted_at: builtAt } }
			})
		);
	const wheel = await mounted('DT 1600', 'rear_wheel', bike.id);
	await mounted('G-One', 'tire', wheel.id);

	await page.goto(`/parts/${wheel.id}`);
	await page
		.getByRole('region', { name: 'Parts on it' })
		.getByRole('link', { name: /G-One/ })
		.click();
	await expect(page.getByRole('heading', { name: 'G-One' })).toBeVisible();
	// On the bike through the wheel.
	await expect(page.getByText('On Grinder since')).toBeVisible();
	await expect(page.getByRole('row', { name: /Mounted on DT 1600/ })).toContainText('Grinder');
});

test('the address of a form opens the part with the form in the pane', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	const pane = page.getByRole('complementary');
	await page.goto(`/parts/${chain.id}/edit`);
	await expect(pane.getByRole('heading', { name: /^Edit/ })).toBeVisible();
	await expect(page.getByRole('region', { name: 'History' })).toBeVisible();
	await expect(page).toHaveURL(`/parts/${chain.id}`);
	await page.keyboard.press('Escape');
	await expect(pane.getByLabel('Ridden before')).toHaveCount(0);

	// The bike itself has no part page.
	await page.goto(`/parts/${bike.id}/service?bike`);
	await expect(pane.getByRole('button', { name: /^Log/ })).toBeVisible();
	await expect(page.getByRole('table')).toBeVisible();
	await expect(page).toHaveURL(`/bikes/${bike.id}`);
});
