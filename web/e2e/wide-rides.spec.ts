import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(isMobile, 'The table and the pane are for wide screens.');
});

test('selects rides in the table and shows them in the pane', async ({ page, user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	const other = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'lube', interval_distance: 30_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [
		{ name: 'Morning loop', start: hoursAgo(9), minutes: 60, kmh: 24 },
		{ name: 'Lunch lap', start: hoursAgo(6), minutes: 30, kmh: 24 },
		{ name: 'Evening spin', start: hoursAgo(3), minutes: 30, kmh: 24 }
	]);

	await page.goto('/rides');
	const pane = page.getByRole('complementary');
	const row = (name: string) => page.getByRole('row', { name: new RegExp(name) });
	const title = (name: string) => pane.getByRole('heading', { name });

	// The latest ride first, the others with a click or the keys.
	await expect(title('Evening spin')).toBeVisible();
	await row('Morning loop').click();
	await expect(title('Morning loop')).toBeVisible();
	await expect(pane.getByRole('link', { name: /Chain A/ })).toContainText('6 km left');
	await page.keyboard.press('ArrowUp');
	await expect(title('Lunch lap')).toBeVisible();
	await expect(pane.getByRole('link', { name: /Chain A/ })).toContainText('6 km over');

	// The choice survives a reload.
	await page.reload();
	await expect(title('Lunch lap')).toBeVisible();

	// Undo moves the ride it was offered for, whatever the pane shows by then.
	await pane.getByLabel('Ridden on').selectOption(other.id);
	await expect(row('Lunch lap')).toContainText('Commuter');
	await expect(pane.getByRole('link', { name: /Chain A/ })).toHaveCount(0);
	await row('Evening spin').click();
	await expect(title('Evening spin')).toBeVisible();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(row('Lunch lap')).toContainText(bike.name);
	await expect(row('Evening spin')).toContainText(bike.name);

	// A filter keeps the pane; a ride moved away leaves the filtered table.
	await page.getByRole('radio', { name: bike.name }).click();
	await expect(row('Evening spin')).toBeVisible();
	await pane.getByLabel('Ridden on').selectOption('');
	await expect(row('Evening spin')).toHaveCount(0);
	await expect(title('Evening spin')).toBeVisible();
	await page.getByRole('radio', { name: 'All bikes' }).click();
	await expect(row('Evening spin')).toContainText('No bike');

	// Deleting goes on with the next older ride.
	await pane.getByRole('button', { name: 'Delete ride' }).click();
	await expect(row('Evening spin')).toHaveCount(0);
	await expect(title('Lunch lap')).toBeVisible();
	await expect(page.getByText('Deleted Evening spin')).toBeHidden({ timeout: 10_000 });
	await expect.poll(async () => ok(await user.api.GET('/v1/activities')).items.length).toBe(2);
	await expect(row('Evening spin')).toHaveCount(0);

	// Escape closes the pane.
	await page.keyboard.press('Escape');
	await expect(pane).toHaveCount(0);
	await row('Morning loop').click();
	await expect(title('Morning loop')).toBeVisible();
});
