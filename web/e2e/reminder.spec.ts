import { expect, ok, test } from './support/fixtures.ts';
import { waitForEmail } from './support/mailpit.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';
import { webUrl } from './support/env.ts';

test('a rule that became due sends one reminder email', async ({ user }) => {
	const { bike, chain, builtAt } = await bikeWithChain(user.api);
	ok(
		await user.api.POST('/v1/service-rules', {
			body: { component_id: chain.id, kind: 'wax', interval_distance: 20_000, starts_at: builtAt }
		})
	);
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);

	// The API checks rules every 2 seconds in these tests (hourly in production).
	const email = await waitForEmail(user.email, /^Maintenance due/, 30_000);
	expect(email.subject).toBe(`Maintenance due: wax (${chain.name})`);
	expect(email.text).toContain(`${chain.name} on ${bike.name}: wax`);
	expect(email.text).toContain('25 of 20 km');
	expect(email.text).toContain(`${webUrl}/notifications/`);
});
