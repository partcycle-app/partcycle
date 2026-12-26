import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(isMobile, 'The tables and the pane are for wide screens.');
});

test('shows the log as a table with the entry and its part', async ({ page, user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 500_000, starts_at: builtAt }
		})
	);
	ok(
		await user.api.POST('/v1/services', {
			body: {
				component_id: chain.id,
				kind: 'clean',
				performed_at: hoursAgo(20).toISOString(),
				notes: 'Very muddy'
			}
		})
	);
	ok(
		await user.api.POST('/v1/measurements', {
			body: {
				component_id: chain.id,
				kind: 'chain_elongation',
				value: 0.2,
				measured_at: hoursAgo(10).toISOString()
			}
		})
	);

	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('link', { name: 'Log', exact: true }).click();
	const pane = page.getByRole('complementary');
	const row = (name: RegExp) => page.getByRole('row', { name });
	const title = pane.getByRole('heading', { level: 2 });
	await expect(title).toHaveText('Measured elongation 0.20 %');

	// The entry with its note, and the part as it is now.
	await row(/Cleaned/).click();
	await expect(title).toHaveText('Cleaned');
	await expect(pane.getByText('Very muddy')).toBeVisible();
	await expect(pane.getByRole('heading', { name: 'Chain A now' })).toBeVisible();
	await expect(pane.locator('li[aria-current]')).toContainText('Cleaned');
	// Only the entry's own buttons, not those of the part as well.
	await expect(pane.getByRole('button', { name: 'Delete entry' })).toBeVisible();
	await expect(pane.getByRole('link', { name: /^(Edit|Delete) part$/ })).toHaveCount(0);
	await page.reload();
	await expect(title).toHaveText('Cleaned');

	// Keys, filter and search.
	await page.keyboard.press('ArrowDown');
	await expect(title).toHaveText('Mounted on Grinder');
	await expect(pane.getByRole('button', { name: 'Delete entry' })).toHaveCount(0);
	await expect(pane.getByRole('link', { name: 'Edit part' })).toBeVisible();
	await page.getByRole('radio', { name: 'Services' }).click();
	await expect(row(/Chain A/)).toHaveCount(1);
	await page.getByRole('radio', { name: 'All', exact: true }).click();
	await page.getByRole('textbox', { name: 'Search log' }).fill('muddy');
	await expect(row(/Chain A/)).toHaveCount(1);
	await page.keyboard.press('Escape');
	await expect(row(/Chain A/)).toHaveCount(3);

	// A service logged from here shows at once.
	await pane.getByRole('link', { name: 'Service' }).click();
	await pane.getByRole('radio', { name: 'Lube' }).click();
	await pane.getByRole('button', { name: 'Log lube' }).click();
	await expect(title).toHaveText('Lubed');
	await expect(row(/Lubed/)).toBeVisible();

	// Deleting waits for Undo.
	await row(/Cleaned/).click();
	await pane.getByRole('button', { name: 'Delete entry' }).click();
	await expect(row(/Cleaned/)).toHaveCount(0);
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(row(/Cleaned/)).toBeVisible();
	await row(/Cleaned/).click();
	await pane.getByRole('button', { name: 'Delete entry' }).click();
	await expect(page.getByText('Deleted service')).toBeHidden({ timeout: 10_000 });
	await page.reload();
	await expect(row(/Lubed/)).toBeVisible();
	await expect(row(/Cleaned/)).toHaveCount(0);

	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
});

test('shows the rides of the bike with what they did to it', async ({ page, user }) => {
	const { bike } = await bikeWithChain(user.api);
	const other = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	await importRides(user.api, [
		{ name: 'Morning loop', start: hoursAgo(9), minutes: 60, kmh: 24 },
		{ name: 'Lunch lap', start: hoursAgo(6), minutes: 30, kmh: 24 }
	]);

	await page.goto(`/bikes/${bike.id}`);
	await page.getByRole('navigation', { name: 'Bike' }).getByRole('link', { name: 'Rides' }).click();
	const pane = page.getByRole('complementary');
	const row = (name: string) => page.getByRole('row', { name: new RegExp(name) });
	await expect(pane.getByRole('heading', { name: 'Lunch lap' })).toBeVisible();
	await expect(page.getByRole('columnheader', { name: 'Bike' })).toHaveCount(0);
	// The pane stands beside the table, not over it.
	await expect
		.poll(async () => {
			const table = await page.getByRole('table').boundingBox();
			const side = await pane.boundingBox();
			return table !== null && side !== null && table.x + table.width <= side.x;
		})
		.toBe(true);
	await page.keyboard.press('ArrowDown');
	await expect(pane.getByRole('heading', { name: 'Morning loop' })).toBeVisible();

	// A ride moved to another bike leaves this one.
	await pane.getByLabel('Ridden on').selectOption(other.id);
	await expect(row('Morning loop')).toHaveCount(0);
	await expect(pane.getByRole('heading', { name: 'Lunch lap' })).toBeVisible();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(row('Morning loop')).toBeVisible();
});
