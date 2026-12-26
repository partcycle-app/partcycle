import { type Api, expect, ok, test } from './support/fixtures.ts';
import { waitForEmail } from './support/mailpit.ts';
import { setMoment } from './support/pick-day.ts';
import { bikeWithChain, dayInput, hoursAgo, importRides } from './support/seed.ts';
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

/** Two due rules on the chain and the reminder's "remind me later" link. */
async function dueReminder(user: { email: string; api: Api }) {
	const { chain, builtAt } = await bikeWithChain(user.api);
	for (const kind of ['wax', 'clean'] as const) {
		ok(
			await user.api.POST('/v1/service-rules', {
				body: { component_id: chain.id, kind, interval_distance: 20_000, starts_at: builtAt }
			})
		);
	}
	await importRides(user.api, [{ name: 'Long one', start: hoursAgo(4), minutes: 60, kmh: 25 }]);
	const email = await waitForEmail(user.email, /^2 maintenance tasks due/, 30_000);
	const link = /https?:\/\/\S+\/notifications\/([0-9a-f-]+)\/snooze\?token=\S+/.exec(email.text);
	if (link === null) {
		throw new Error(`no snooze link in: ${email.text}`);
	}
	return { link: link[0], id: link[1] ?? '', chain };
}

test('the email link snoozes some parts without signing in', async ({ browser, user }) => {
	const { link, id, chain } = await dueReminder(user);

	// A browser without a session: the link's token is enough.
	const context = await browser.newContext();
	const page = await context.newPage();
	await page.goto(link);
	const sheet = page.getByRole('dialog', { name: 'Remind me later' });
	await expect(sheet.getByText('Which parts?')).toBeVisible();
	await expect(
		sheet.getByRole('checkbox', { name: new RegExp(`${chain.name}, wax`) })
	).toBeChecked();
	await sheet.getByRole('checkbox', { name: new RegExp(`${chain.name}, clean`) }).uncheck();
	// A time of its own can be up to 30 days away, later than the presets.
	await sheet.getByRole('radio', { name: 'Pick a time' }).click();
	const own = dayInput(hoursAgo(-24 * 12));
	await setMoment(page, sheet.getByRole('button', { name: /^Remind me at:/ }), `${own}T17:30`);
	await expect(sheet).toContainText('17:30, the parts stay due');
	await sheet.getByRole('radio', { name: 'In 3 days' }).click();
	await expect(sheet).toContainText('08:00, the parts stay due');
	await sheet.getByRole('button', { name: 'Remind me' }).click();

	await expect(page.getByRole('heading', { name: /^Reminding you \w{3} 08:00$/ })).toBeVisible();
	const snoozed = ok(await user.api.GET('/v1/notifications/{id}', { params: { path: { id } } }));
	expect(new Date(snoozed.snoozed_until ?? 0).getHours()).toBe(8);
	expect(snoozed.snoozed_items).toHaveLength(1);

	// Undo from the toast.
	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(sheet).toBeVisible();
	await expect
		.poll(async () => {
			const view = ok(await user.api.GET('/v1/notifications/{id}', { params: { path: { id } } }));
			return view.snoozed_until ?? null;
		})
		.toBeNull();
	await context.close();
});

test('signed in, the email link lands on the garage', async ({ page, user }) => {
	const { link, id } = await dueReminder(user);

	await page.goto(link);
	const sheet = page.getByRole('dialog', { name: 'Remind me later' });
	await sheet.getByRole('button', { name: 'Remind me' }).click();

	await expect(page.getByText(/^Reminding you (Mon|Tue|Wed|Thu|Fri|Sat|Sun) 08:00$/)).toBeVisible();
	await expect(page).toHaveURL(/\/$/);
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
	const snoozed = ok(await user.api.GET('/v1/notifications/{id}', { params: { path: { id } } }));
	expect(snoozed.snoozed_items).toBeNull();
});

test('the email link unsubscribes without signing in', async ({ browser, user }) => {
	const { link } = await dueReminder(user);
	const emailsOn = async () =>
		ok(await user.api.GET('/v1/users/me/notification-settings')).kinds.service_due.email;

	const context = await browser.newContext();
	const page = await context.newPage();
	await page.goto(link.replace('/snooze?', '/unsubscribe?'));
	await expect(
		page.getByRole('heading', { name: 'Stop emails about due services?' })
	).toBeVisible();
	// Opening the link alone changes nothing.
	expect(await emailsOn()).toBe(true);
	await page.getByRole('button', { name: 'Unsubscribe' }).click();
	await expect(page.getByRole('heading', { name: 'You’re unsubscribed' })).toBeVisible();
	expect(await emailsOn()).toBe(false);

	await page.getByRole('button', { name: 'Undo' }).click();
	await expect(page.getByRole('button', { name: 'Unsubscribe' })).toBeVisible();
	expect(await emailsOn()).toBe(true);
	await context.close();
});
