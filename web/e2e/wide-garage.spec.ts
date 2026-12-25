import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('the wide garage filters the parts by bike and settles a double ride', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'Phones have a list of their own.');
	const rule = async (id: string, startsAt: string) => {
		ok(
			await user.api.POST('/v1/service-rules', {
				body: { component_id: id, kind: 'wax', interval_distance: 500_000, starts_at: startsAt }
			})
		);
	};
	const first = await bikeWithChain(user.api);
	const second = await bikeWithChain(user.api, { bike: 'Trail', chain: 'Chain D' });
	await rule(first.chain.id, first.builtAt);
	await rule(second.chain.id, second.builtAt);
	await importRides(
		user.api,
		[{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }],
		first.bike.id
	);
	const again = await importRides(
		user.api,
		[{ name: 'Morning loop again', start: hoursAgo(5.8), minutes: 60, kmh: 30 }],
		first.bike.id
	);
	expect(again.conflicts).toBe(1);

	await page.goto('/');
	const names = page.getByRole('table').locator('[data-row] a');
	await expect(names).toHaveText(['Chain A', 'Chain D']);
	await page.getByRole('radio', { name: 'Trail' }).check();
	await expect(names).toHaveText(['Chain D']);

	// Choosing a part replaces the rides; closing brings them back.
	const pane = page.getByRole('complementary');
	await expect(pane.getByRole('heading', { name: 'Same ride twice' })).toBeVisible();
	await names.first().click();
	await expect(pane.getByRole('heading', { name: 'Chain D' })).toBeVisible();
	await page.keyboard.press('Escape');

	await pane.getByRole('button', { name: /24\.0 km/ }).click();
	await expect(page.getByText('Kept Morning loop')).toBeVisible();
	await expect(pane.getByRole('heading', { name: 'Same ride twice' })).toHaveCount(0);
});
