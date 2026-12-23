import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('a due part lights up in the drawing, and a click selects a part', async ({
	page,
	user,
	isMobile
}) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	const headset = ok(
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
			body: { component_id: chain.id, kind: 'wax', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/bikes/${bike.id}`);
	await expect(page.locator('path.stroke-primary')).toHaveCount(1);
	if (isMobile) {
		await expect(page.locator('path[data-part]')).toHaveCount(0);
		return;
	}

	await expect(page.getByRole('heading', { name: 'Chain A' })).toBeVisible();
	await page.locator(`path[data-part="${headset.id}"]`).first().click();
	await expect(page.getByRole('heading', { name: 'Lower headset' })).toBeVisible();
	await expect(page).toHaveURL(new RegExp(`part=${headset.id}`));
});
