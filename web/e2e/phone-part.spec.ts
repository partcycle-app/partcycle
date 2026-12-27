import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test.beforeEach(({ isMobile }) => {
	test.skip(!isMobile, 'Wide screens have the diagram of the wide part page.');
});

test('the wear diagram shows an example, then what was measured', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto(`/parts/${chain.id}`);
	const curve = page.getByRole('region', { name: 'Elongation' });
	await expect(curve).toContainText('Measure to show the diagram');
	await expect(curve.getByRole('img')).toHaveCount(0);

	await curve.getByRole('link', { name: 'Measure' }).click();
	const sheet = page.getByRole('dialog');
	await sheet.getByLabel('Elongation').fill('0.25');
	await sheet.getByRole('button', { name: 'Log measurement' }).click();

	await expect(curve.getByRole('img', { name: /0\.25 % at 25 km/ })).toBeVisible();
	await expect(curve).toContainText('Worn at about 50 km');
	await expect(curve).toContainText('30 km from now');
	await expect(curve).toContainText('0.50 % Limit, our recommendation');
});

test('a tap on the wear diagram reads it above the curve', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);
	ok(
		await user.api.POST('/v1/measurements', {
			body: {
				component_id: chain.id,
				kind: 'chain_elongation',
				value: 0.25,
				measured_at: hoursAgo(1).toISOString()
			}
		})
	);
	await page.goto(`/parts/${chain.id}`);
	const curve = page.getByRole('region', { name: 'Elongation' });
	const reader = curve.getByRole('slider', { name: 'Read the diagram' });
	await expect(curve).toContainText('Worn at about 50 km');

	const { width = 0 } = (await reader.boundingBox()) ?? {};
	await reader.tap({ position: { x: width / 2, y: 60 } });
	await expect(curve).toContainText('0.25 % at 25 km');
	await expect(curve).toContainText('on Grinder');
	await expect(curve).not.toContainText('Worn at about');

	await reader.tap({ position: { x: width - 10, y: 60 } });
	await expect(curve).toContainText('Limit of 0.50 % reached');

	// Tapping elsewhere brings the forecast back.
	await page.getByRole('heading', { name: 'History' }).tap();
	await expect(curve).toContainText('Worn at about 50 km');
});
