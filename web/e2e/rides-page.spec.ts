import { expect, ok, test, type Schemas } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

/** A ride already here and an import that overlaps it by half. */
async function conflict(api: Parameters<typeof bikeWithChain>[0]) {
	const { bike } = await bikeWithChain(api);
	await importRides(api, [{ name: 'Morning loop', start: hoursAgo(6), minutes: 60, kmh: 24 }]);
	const report = await importRides(api, [
		{ name: 'Long version', start: hoursAgo(5.5), minutes: 60, kmh: 30 }
	]);
	expect(report.conflicts).toBe(1);
	return bike;
}

test('resolves an overlap by tapping the ride to keep', async ({ page, user, isMobile }) => {
	await conflict(user.api);

	if (isMobile) {
		// The garage banner leads here; wide screens settle it in the garage.
		await page.goto('/');
		await page.getByRole('link', { name: 'Same ride twice, pick one' }).click();
	} else {
		await page.goto('/rides');
	}
	const toResolve = page.getByRole('region', { name: 'Same ride twice' });
	await expect(toResolve).toContainText('Pick the one to keep.');

	// Undo keeps the conflict.
	await toResolve.getByRole('button', { name: /Morning loop/ }).click();
	await expect(toResolve).toBeHidden();
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(toResolve).toBeVisible();

	// Keep the new ride; the step runs once the toast is gone.
	await toResolve.getByRole('button', { name: /Long version/ }).click();
	await expect(page.getByText('Kept Long version')).toBeVisible();
	await expect(page.getByText('Kept Long version')).toBeHidden({ timeout: 10_000 });
	await expect
		.poll(async () => ok(await user.api.GET('/v1/activity-conflicts')).items.length)
		.toBe(0);
	const rides = ok(await user.api.GET('/v1/activities')).items;
	expect(rides.map((r) => r.name)).toEqual(['Long version']);
	await expect(page.getByRole('link', { name: /Long version/ })).toBeVisible();
	await expect(page.getByRole('link', { name: /Morning loop/ })).toHaveCount(0);
});

test('moves a ride to another bike and deletes it', async ({ page, user, isMobile }) => {
	const { bike } = await bikeWithChain(user.api);
	const other = ok(await user.api.POST('/v1/bikes', { body: { name: 'Commuter' } }));
	await importRides(user.api, [{ name: 'Evening spin', start: hoursAgo(3), minutes: 30, kmh: 24 }]);

	await page.goto('/rides');
	await expect(
		isMobile
			? page.getByRole('link', { name: /Evening spin/ })
			: page.getByRole('row', { name: /Evening spin/ })
	).toContainText(bike.name);
	if (isMobile) {
		await page.getByRole('link', { name: /Evening spin/ }).click();
	} else {
		// Wide screens show the ride in the pane; its page still works.
		const [ride] = ok(await user.api.GET('/v1/activities')).items;
		await page.goto(`/rides/${ride?.id ?? ''}`);
	}
	await expect(page.getByRole('heading', { name: 'Evening spin' })).toBeVisible();
	await expect(page.getByText('From GPX upload')).toBeVisible();

	const riddenOn = page.getByRole('main').getByLabel('Ridden on');
	await riddenOn.selectOption(other.id);
	await expect(page.getByText('Moved to Commuter')).toBeVisible();
	await expect(riddenOn).toHaveValue(other.id);
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(riddenOn).toHaveValue(bike.id);

	await page.getByRole('button', { name: 'Delete ride' }).click();
	await expect(page.getByRole('heading', { name: 'Rides', exact: true })).toBeVisible();
	await expect(page.getByRole('link', { name: /Evening spin/ })).toHaveCount(0);
	await expect(page.getByText('Deleted Evening spin')).toBeHidden({ timeout: 10_000 });
	await expect.poll(async () => ok(await user.api.GET('/v1/activities')).items.length).toBe(0);
});

test('shows what a ride did to the parts', async ({ page, user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/components', {
			body: {
				name: 'DT 1800',
				type: 'rear_wheel',
				mount: { parent_id: bike.id, slot: 'rear_wheel', mounted_at: builtAt }
			}
		})
	);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: 40_000, starts_at: builtAt }
		})
	);
	const ride = async (name: string, type: Schemas['ActivityType'], hours: number, km: number) =>
		ok(
			await user.api.POST('/v1/activities', {
				body: {
					name,
					type,
					started_at: hoursAgo(hours).toISOString(),
					distance: km * 1000,
					moving_time: 3600
				}
			})
		);
	const outside = await ride('Evening loop', 'gravel_ride', 8, 25);
	const rollers = await ride('Rollers', 'virtual_ride', 5, 20);
	ok(
		await user.api.POST('/v1/services', {
			body: { component_id: chain.id, kind: 'wax', performed_at: hoursAgo(2).toISOString() }
		})
	);

	await page.goto(`/rides/${outside.id}`);
	const parts = page.getByRole('region', { name: 'What it did to the parts' });
	await expect(parts.getByRole('link', { name: /Chain A/ })).toContainText(
		/Wax, was 40\skm.*15 km left/
	);
	const more = parts.getByRole('button', { name: /1 more part/ });
	await expect(parts.getByRole('link', { name: /DT 1800/ })).toHaveCount(0);
	await more.click();
	await expect(parts.getByRole('link', { name: /DT 1800/ })).toContainText('25 km ridden');

	// Indoors only the drivetrain counts. The chain is waxed by now, but was due then.
	await page.goto(`/rides/${rollers.id}`);
	await expect(parts.getByRole('link', { name: /Chain A/ })).toContainText(
		/Wax, was 15\skm\. Waxed .*5 km over/
	);
	await expect(parts.getByRole('button', { name: /1 part not counted/ })).toBeVisible();

	// Without a bike there is nothing to show.
	await page.getByRole('main').getByLabel('Ridden on').selectOption('');
	await expect(parts).toHaveCount(0);
	await expect(page.getByText('Choose a bike and the ride counts for its parts.')).toBeVisible();
});
