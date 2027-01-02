import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(isMobile, 'The table and the pane are for wide screens.');
});

test('services and swaps in the pane, with keys only', async ({ page, user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(await user.api.POST('/v1/components', { body: { name: 'Chain B', type: 'chain' } }));
	ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'Lower headset',
				type: 'headset',
				mount: { parent_id: bike.id, slot: 'headset', mounted_at: builtAt }
			}
		})
	);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/bikes/${bike.id}`);
	const pane = page.getByRole('complementary');
	const row = (name: string) => page.getByRole('row', { name: new RegExp(name) });
	await expect(pane.getByRole('heading', { name: 'Chain A' })).toBeVisible();
	await expect(row('Chain A')).toContainText('over');
	await expect(row('Chain A').getByTitle('Chain A: Lube')).toBeVisible();

	// Down to the headset and back up.
	await page.keyboard.press('ArrowDown');
	await expect(pane.getByRole('heading', { name: 'Lower headset' })).toBeVisible();
	await page.keyboard.press('ArrowUp');
	await expect(pane.getByRole('heading', { name: 'Chain A' })).toBeVisible();

	// Escape leaves the form; the second time it is saved.
	await page.keyboard.press('l');
	await expect(pane.getByRole('button', { name: 'Log lube' })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(pane.getByRole('button', { name: 'Unmount' })).toHaveCount(0);
	await expect(pane.getByRole('link', { name: 'Unmount' })).toBeVisible();
	await page.keyboard.press('l');
	await expect(pane.getByRole('button', { name: 'Log lube' })).toBeVisible();
	await page.keyboard.press('Control+Enter');
	await expect(page.getByText('Logged lube')).toBeVisible();
	await expect(row('Chain A')).toContainText('left');
	await expect(pane.getByText('Lubed')).toBeVisible();

	// The new part takes over the selection.
	await page.keyboard.press('s');
	await expect(pane.getByRole('heading', { name: 'Swap chain' })).toBeVisible();
	await page.keyboard.press('Control+Enter');
	await expect(pane.getByRole('heading', { name: 'Chain B' })).toBeVisible();
	await expect(row('Chain A')).toHaveCount(0);
	await expect(page).toHaveURL(new RegExp(`/bikes/${bike.id}`));

	// Escape closes the pane, choosing a part opens it again.
	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
	await page.getByRole('table').getByRole('link', { name: 'Chain B' }).click();
	await expect(pane.getByRole('heading', { name: 'Chain B' })).toBeVisible();
});

test('a double click opens the page of a part', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	await page.goto(`/bikes/${bike.id}`);
	const pane = page.getByRole('complementary');
	const row = page.getByRole('table').getByRole('link', { name: 'Chain A' });
	await expect(pane.getByRole('heading', { name: 'Chain A' })).toBeVisible();

	await row.dblclick();
	await expect(page).toHaveURL(new RegExp(`/parts/${chain.id}$`));
	await expect(page.getByRole('heading', { level: 1, name: 'Chain A' })).toBeVisible();

	// Back at the table, also while the first click still opens the pane.
	await page.goBack();
	await expect(page).toHaveURL(new RegExp(`/bikes/${bike.id}`));
	await expect(pane.getByRole('heading', { name: 'Chain A' })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
	await row.dblclick();
	await expect(page).toHaveURL(new RegExp(`/parts/${chain.id}$`));
	await expect(page.getByRole('heading', { level: 1, name: 'Chain A' })).toBeVisible();
});

test('sorts and searches the parts', async ({ page, user }) => {
	const { bike, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'Acros headset',
				type: 'headset',
				mount: { parent_id: bike.id, slot: 'headset', mounted_at: builtAt }
			}
		})
	);

	await page.goto(`/bikes/${bike.id}`);
	const names = page.getByRole('table').locator('[data-row] a');
	await expect(names).toHaveText(['Chain A', 'Acros headset']);
	await expect(page.getByRole('rowheader', { name: 'Drivetrain 1' })).toBeVisible();

	const part = page.getByRole('columnheader', { name: 'Part' });
	await part.getByRole('button').click();
	await expect(names).toHaveText(['Acros headset', 'Chain A']);
	await expect(part).toHaveAttribute('aria-sort', 'ascending');
	await part.getByRole('button').click();
	await expect(names).toHaveText(['Chain A', 'Acros headset']);
	await part.getByRole('button').click();
	await expect(page.getByRole('rowheader', { name: 'Drivetrain 1' })).toBeVisible();

	await page.keyboard.press('/');
	await page.keyboard.type('head');
	await expect(names).toHaveText(['Acros headset']);
	await page.keyboard.type('x');
	await expect(page.getByText('No part matches “headx”.')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(names).toHaveCount(2);
});

test('changes to the table when the window becomes wide', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	await page.setViewportSize({ width: 800, height: 900 });
	await page.goto(`/bikes/${bike.id}`);
	await expect(page.getByRole('button', { name: /Drivetrain/ })).toBeVisible();
	await expect(page.getByRole('table')).toHaveCount(0);
	await page.setViewportSize({ width: 1440, height: 900 });
	await expect(page.getByRole('row', { name: /Chain A/ })).toBeVisible();
	await page.setViewportSize({ width: 800, height: 900 });
	await expect(page.getByRole('table')).toHaveCount(0);
	await expect(page.getByRole('button', { name: /Drivetrain/ })).toBeVisible();
});

test('leads back from a part to the one it was opened from', async ({ page, user }) => {
	const { bike, builtAt } = await bikeWithChain(user.api);
	const mounted = async (name: string, type: 'rear_wheel' | 'tire', parent: string) =>
		ok(
			await user.api.POST('/v1/components', {
				body: { name, type, mount: { parent_id: parent, slot: type, mounted_at: builtAt } }
			})
		);
	const wheel = await mounted('DT 1600', 'rear_wheel', bike.id);
	await mounted('G-One', 'tire', wheel.id);

	await page.goto(`/bikes/${bike.id}?part=${wheel.id}`);
	const pane = page.getByRole('complementary');
	const back = pane.getByRole('button', { name: 'Back' });
	const title = (name: string) => pane.getByRole('heading', { name, exact: true });
	await expect(title('DT 1600')).toBeVisible();
	await expect(back).toHaveCount(0);
	// What comes up next, and a reminder where there is none.
	await expect(pane.getByRole('link', { name: 'G-One Tire No reminder' })).toBeVisible();
	await expect(pane.getByRole('button', { name: 'Set up reminder for G-One' })).toBeVisible();

	await pane.getByRole('link', { name: /^G-One/ }).click();
	await expect(title('G-One')).toBeVisible();
	await back.click();
	await expect(title('DT 1600')).toBeVisible();
	await expect(back).toHaveCount(0);

	// Also after a form, but not once another part was picked in the table.
	await pane.getByRole('link', { name: /^G-One/ }).click();
	await expect(title('G-One')).toBeVisible();
	await page.keyboard.press('s');
	await page.keyboard.press('Escape');
	await expect(back).toBeVisible();
	await page.getByRole('row', { name: /Chain A/ }).click();
	await expect(title('Chain A')).toBeVisible();
	await expect(back).toHaveCount(0);
});
