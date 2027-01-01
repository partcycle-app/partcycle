import { expect, ok, test } from './support/fixtures.ts';
import { expectSaved, partForm } from './support/part-form.ts';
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

test('logs a service on the bike itself', async ({ page, user, isMobile }) => {
	const { bike } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: {
				component_id: bike.id,
				kind: 'clean',
				interval_distance: 20_000,
				starts_at: hoursAgo(24).toISOString()
			}
		})
	);
	await importRides(user.api, [{ name: 'Mud', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	// A bike is no component to the API: asking for one is a 404, which the
	// fixtures don't let pass.
	await page.goto(`/bikes/${bike.id}`);
	const main = page.getByRole('main');
	if (isMobile) {
		await main.getByRole('link', { name: /^Log cleaning/ }).click();
	} else {
		// The pane starts with a part, although only the bike is due.
		await expect(main.getByRole('heading', { name: 'Chain A' })).toBeVisible();
		await main.getByRole('link', { name: 'Frame' }).click();
	}
	await page.getByRole('button', { name: 'Log cleaning' }).click();
	await expect
		.poll(async () => {
			const params = { path: { id: bike.id } };
			return ok(await user.api.GET('/v1/components/{id}/services', { params })).items.length;
		})
		.toBe(1);
});

test('keeps "Push back" on offer when another service is chosen', async ({
	page,
	user,
	isMobile
}) => {
	const { chain, builtAt } = await bikeWithChain(user.api);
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

	await page.goto(`/parts/${chain.id}/service`);
	const sheet = partForm(page, isMobile);
	await expect(sheet.getByRole('radio', { name: 'Lube' })).toBeChecked();
	await sheet.getByRole('radio', { name: 'Clean' }).click();
	await sheet.getByLabel('Elongation').fill('0.2');
	await sheet.getByRole('radio', { name: 'Push back' }).click();
	// Only the lube is due, so that is what gets pushed back.
	await expect(sheet.getByText('Push the lube back by')).toBeVisible();
	await sheet.getByLabel('Note').fill('Still quiet');
	// Nothing typed is lost on the way to the other tab and back.
	await sheet.getByRole('radio', { name: 'Log service' }).click();
	await expect(sheet.getByRole('radio', { name: 'Clean' })).toBeChecked();
	await expect(sheet.getByLabel('Elongation')).toHaveValue('0.2');
	await expect(sheet.getByLabel('Note')).toHaveValue('Still quiet');
	await sheet.getByRole('radio', { name: 'Push back' }).click();
	await sheet.getByRole('button', { name: /^Push back/ }).click();
	await expect(page.getByText(/^Pushed back/)).toBeVisible();

	const state = ok(
		await user.api.GET('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })
	);
	expect(state.status.deferred.count).toBe(1);
});

test('what was measured at a service is an entry of its own', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	const log = async (): Promise<void> => {
		await page.goto(`/parts/${chain.id}/service`);
		await page.getByRole('radio', { name: 'Lube' }).click();
		await page.getByRole('textbox', { name: /elongation/i }).fill('0.25');
		await page.getByRole('button', { name: 'Log lube' }).click();
		await expectSaved(page, 'Logged lube', `/parts/${chain.id}`);
	};
	const main = page.getByRole('main');
	await log();
	await page.getByRole('button', { name: 'Undo' }).click();
	const path = { id: chain.id };
	await expect
		.poll(async () => {
			const params = { path };
			const [services, measurements] = await Promise.all([
				user.api.GET('/v1/components/{id}/services', { params }),
				user.api.GET('/v1/components/{id}/measurements', { params })
			]);
			return ok(services).items.length + ok(measurements).items.length;
		})
		.toBe(0);

	await log();
	await page.goto(`/parts/${chain.id}`);
	const history = main.getByRole('region', { name: 'History' });
	await expect(history.getByText('Lubed', { exact: true })).toBeVisible();
	await expect(history.getByText('Measured elongation 0.25 %')).toBeVisible();
});
