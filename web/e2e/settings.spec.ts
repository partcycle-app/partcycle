import { expect, ok, test } from './support/fixtures.ts';
import { legalUrls } from './support/env.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('turns emails off and changes the units', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await importRides(user.api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	await page.goto('/more');
	await expect(page.getByText(/^Version (v\S+ \()?[0-9a-f]{7}\)?$/)).toBeVisible();
	await expect(page.getByRole('link', { name: 'Terms of service' })).toHaveAttribute(
		'href',
		legalUrls.terms
	);
	await expect(page.getByRole('link', { name: 'Privacy policy' })).toHaveAttribute(
		'href',
		legalUrls.privacy
	);

	const settings = async () => ok(await user.api.GET('/v1/users/me/notification-settings'));
	const email = page.getByRole('group', { name: 'Email' });
	const service = email.getByRole('switch', { name: 'Service due' });
	await expect(service).toBeChecked();
	// The whole row is the target.
	await page.getByText('Service due').click();
	await expect(service).not.toBeChecked();
	await expect.poll(async () => (await settings()).kinds.service_due.email).toBe(false);

	// News is off until it is wanted.
	const imports = email.getByRole('switch', { name: 'Import finished' });
	await expect(imports).not.toBeChecked();
	await imports.click();
	await expect.poll(async () => (await settings()).kinds.import_finished.email).toBe(true);

	// Without email, no kind can be on.
	await email.getByRole('switch', { name: 'Email' }).click();
	await expect(email.getByRole('switch', { name: 'Part worn' })).not.toBeChecked();
	await expect(email.getByRole('switch', { name: 'Part worn' })).toBeDisabled();
	await expect.poll(async () => (await settings()).channels.email.enabled).toBe(false);
	expect((await settings()).kinds.part_worn.email).toBe(true);

	await page.getByRole('radio', { name: 'Imperial' }).click();
	await expect
		.poll(async () => ok(await user.api.GET('/v1/users/me')).unit_system)
		.toBe('imperial');
	await page.goto('/rides');
	await expect(page.getByRole('link', { name: /Morning loop/ })).toBeVisible();
	await expect(page.getByRole('main')).toContainText('14.9 mi');
});

test('shows the old setting again when saving fails', async ({ page, user }) => {
	await bikeWithChain(user.api);
	await page.goto('/more');
	await page.route('**/v1/users/me/notification-settings', (route) =>
		route.request().method() === 'GET'
			? route.continue()
			: route.fulfill({
					status: 429,
					contentType: 'application/problem+json',
					json: { type: 'about:blank', title: 'Too Many Requests', status: 429 }
				})
	);
	await page.getByRole('switch', { name: 'Service due' }).click();
	await expect(page.getByRole('alert')).toContainText('Too many tries');
	await expect(page.getByRole('switch', { name: 'Service due' })).toBeChecked();
});
