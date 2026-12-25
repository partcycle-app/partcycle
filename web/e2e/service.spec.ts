import { expect, ok, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('a due service shows up in the garage and is logged from the sheet', async ({
	page,
	user,
	isMobile
}) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	const rule = ok(
		await user.api.POST('/v1/service-rules', {
			body: {
				component_id: chain.id,
				kind: 'lube',
				interval_distance: 20_000,
				starts_at: builtAt
			}
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	await page.goto('/');
	if (isMobile) {
		const attention = page.getByRole('region', { name: /Needs attention/ });
		await expect(attention).toContainText('Lube Chain A');
		await expect(attention).toContainText(bike.name);
		await attention.getByRole('link', { name: /Lube Chain A/ }).click();
	} else {
		const row = page.getByRole('table').getByRole('row', { name: /Chain A/ });
		await expect(row).toContainText(bike.name);
		await row.getByRole('button', { name: 'Log service for Chain A' }).click();
	}

	// A sheet on phones, the pane next to the table on wide screens.
	const sheet = page.getByRole(isMobile ? 'dialog' : 'complementary');
	await expect(sheet).toBeVisible();
	// The due kind is preselected.
	await expect(sheet.getByRole('radio', { name: 'Lube' })).toBeChecked();
	await sheet.getByLabel('Note').fill('Dripping wet');
	await sheet.getByRole('button', { name: 'Log lube' }).click();
	await expect(page.getByText('Logged lube')).toBeVisible();

	const state = ok(
		await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })
	);
	expect(state.status.due).toBe(false);
	expect(state.status.last_service_id).not.toBeNull();
	const service = ok(
		await user.api.GET('/v1/services/{id}', {
			params: { path: { id: state.status.last_service_id ?? '' } }
		})
	);
	expect(service.notes).toBe('Dripping wet');

	await page.goto('/');
	await expect(
		page.getByRole('main').getByRole('link', { name: new RegExp(`^${bike.name}`) })
	).toBeVisible();
	await expect(page.getByRole('region', { name: /Needs attention/ })).toHaveCount(0);
});
