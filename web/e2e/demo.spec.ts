import { seedDemo } from '../scripts/demo/seed.ts';
import { expect, test } from './support/fixtures.ts';

// `make demo` fills its account with the same data.
test('the demo data fits the API and shows up in the garage', async ({ page, user }) => {
	test.setTimeout(60_000);
	await seedDemo(user.api);

	await page.goto('/');
	const garage = page.getByRole('main');
	for (const bike of ['Gravel', 'Road', 'Hardtail', 'Trail bike']) {
		const link = garage.getByRole('link', { name: new RegExp(`^${bike}\\b`) });
		await expect(link.first()).toBeVisible();
	}
	// The gravel chain is due for wax.
	await expect(garage.getByText('Chain A').first()).toBeVisible();
});
