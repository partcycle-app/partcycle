import { expect, ok, test } from './support/fixtures.ts';
import { pickDay } from './support/pick-day.ts';
import { pick, remindMe } from './support/remind-me.ts';
import { dayInput, hoursAgo } from './support/seed.ts';

test('adds a bike from a build with its parts and reminders', async ({ page, user, isMobile }) => {
	await page.goto('/');
	await expect(page.getByRole('heading', { name: 'Add your first bike' })).toBeVisible();
	await page.getByRole('link', { name: 'Add bike' }).click();

	// In three steps on a phone, on one page on wide screens.
	const next = page.getByRole('button', { name: isMobile ? 'Continue' : 'Add bike' });
	const heading = (name: string) => page.getByRole('heading', { name });

	// Step 1: the kind of bike.
	await expect(heading(isMobile ? 'What kind of bike?' : 'Add bike')).toBeVisible();
	await page.getByText('MTB hardtail').click();
	if (isMobile) {
		await next.click();
		await expect(heading('Check the parts')).toBeVisible();
	}

	// Step 2: name and distance; untick the headset, add one wheel bearing.
	await next.click();
	await expect(page.getByText('Give the bike a name.')).toBeVisible();
	await page.getByLabel('Name').fill('Trail');
	await page.getByLabel('Already ridden').fill('1,200');
	await page.getByRole('checkbox', { name: /^Headset/ }).uncheck();
	await page.getByRole('checkbox', { name: /^Front bearing, left/ }).check();

	// Step 3: the reminders that fit; only what is ticked is set up.
	if (isMobile) {
		await next.click();
		await expect(heading('Reminders')).toBeVisible();
	}
	await expect(page.getByRole('checkbox', { name: / every /, checked: true })).toHaveCount(0);
	await expect(page.getByRole('button', { name: /^Remind me, .* every / })).toHaveCount(0);
	await pick(page, isMobile, 'Service lower legs every 50 h', 'Fork');
	await pick(page, isMobile, 'Pad check every 500 km', 'Front brake pads');
	await page.getByRole('button', { name: /^Add bike/ }).click();

	await expect(page.getByRole('heading', { name: 'Trail' })).toBeVisible();
	await expect(page.getByText('Trail added')).toBeVisible();

	const bikes = ok(await user.api.GET('/v1/bikes')).items;
	expect(bikes).toHaveLength(1);
	expect(bikes[0]).toMatchObject({
		name: 'Trail',
		bike_type: 'hardtail',
		is_default: true,
		initial_distance: 1_200_000
	});
	const parts = ok(await user.api.GET('/v1/components')).items;
	const names = parts.map((p) => p.name);
	expect(names).toContain('Front bearing, left');
	expect(names).not.toContain('Headset');
	expect(names).not.toContain('Rear bearing, left');
	expect(parts.find((p) => p.type === 'chain')?.usage.distance).toBe(1_200_000);
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => r.kind).sort()).toEqual(['lower_leg_service', 'pad_check']);
	// Never serviced, so a rule shorter than what the bike has ridden is due.
	const pads = rules.find((r) => r.kind === 'pad_check');
	expect(pads?.status).toMatchObject({ distance: 1_200_000, due: true });
});

test('the garage offers to add another bike', async ({ page, user, isMobile }) => {
	ok(await user.api.POST('/v1/bikes', { body: { name: 'Old' } }));
	await page.goto('/');
	await page.getByRole('link', { name: 'Add bike' }).click();
	await expect(
		page.getByRole('heading', { name: isMobile ? 'What kind of bike?' : 'Add bike' })
	).toBeVisible();
	await page.getByRole('link', { name: 'Garage' }).first().click();
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
});

test('keeps what was picked on the one page of wide screens', async ({ page, user, isMobile }) => {
	test.skip(isMobile, 'Phones have steps.');
	await page.goto('/bikes/new');
	const pane = page.getByRole('complementary', { name: 'Your bike' });
	const wax = remindMe(page, 'Chain').button;
	const chain = page.getByRole('checkbox', { name: 'Chain', exact: true });
	const reminders = (count: number) =>
		expect(pane.getByRole('definition').nth(1)).toHaveText(String(count));

	await pick(page, isMobile, 'Wax every 300 km', 'Chain');
	await reminders(1);
	// A part that is not there has no reminder; with the part it is back.
	await chain.uncheck();
	await expect(wax).toHaveCount(0);
	await reminders(0);
	await chain.check();
	await expect(wax).toContainText('Wax every 300 km');
	// So it is after a look at another kind of bike.
	await page.getByRole('checkbox', { name: 'Headset' }).uncheck();
	await page.getByText('MTB hardtail').click();
	await expect(page.getByRole('checkbox', { name: 'Headset' })).toBeChecked();
	await page.getByText('Gravel').first().click();
	await expect(page.getByRole('checkbox', { name: 'Headset' })).not.toBeChecked();
	await expect(wax).toContainText('Wax every 300 km');

	await page.getByRole('button', { name: 'Select the usual reminders' }).click();
	await page.getByRole('button', { name: 'Clear all reminders' }).click();
	await expect(wax).toContainText('None');
	await reminders(0);

	await page.getByLabel('Name').fill('Commuter');
	await page.keyboard.press('Control+Enter');
	await expect(page.getByText('Commuter added')).toBeVisible();
	const parts = ok(await user.api.GET('/v1/components')).items;
	expect(parts.map((p) => p.name)).not.toContain('Headset');
	expect(ok(await user.api.GET('/v1/service-rules')).items).toHaveLength(0);
});

test('sets up reminders with our interval or one of their own', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(!isMobile, 'Wide screens have a list at the part.');
	await page.goto('/bikes/new');
	const next = page.getByRole('button', { name: 'Continue' });
	await next.click();
	await page.getByLabel('Name').fill('Grinder');
	await next.click();
	const heading = (name: string) => page.getByRole('heading', { name });

	// The usual one uses our interval; no maker has one while the brand is not known.
	await page.getByRole('checkbox', { name: 'Hub service every 10,000 km Front wheel' }).check();
	const change = page.getByRole('button', {
		name: 'Change reminder: Hub service every 10,000 km, Front wheel'
	});
	await change.click();
	await expect(page.getByRole('radio', { name: /^Our recommendation/ })).toBeChecked();
	// The browser's way back leads to the setup, not out of it.
	await page.goBack();
	await expect(heading('Change reminder')).toHaveCount(0);
	await expect(change).toBeFocused();
	await change.click();
	await expect(page.getByRole('radio', { name: /^Manufacturer/ })).toHaveCount(0);
	await page.getByRole('radio', { name: /^Your own/ }).check();
	await page.getByRole('textbox', { name: /Distance/ }).fill('8000');
	await page.getByRole('button', { name: 'Change reminder', exact: true }).click();
	await expect(
		page.getByRole('checkbox', { name: 'Hub service every 8,000 km Front wheel' })
	).toBeChecked();

	// Nothing is suggested for the bottom bracket.
	const add = page.getByRole('button', { name: 'Add reminder, Bottom bracket' });
	await add.click();
	await page.keyboard.press('Escape');
	await expect(heading('Add reminder')).toHaveCount(0);
	await add.click();
	await page.getByRole('radio', { name: 'Replace' }).click();
	await page.getByRole('textbox', { name: /Distance/ }).fill('9000');
	await page.getByRole('button', { name: 'Add reminder', exact: true }).click();
	await expect(
		page.getByRole('checkbox', { name: 'Replace every 9,000 km Bottom bracket' })
	).toBeChecked();

	// Lube instead of the usual wax.
	const wax = page.getByRole('checkbox', { name: 'Wax every 300 km Chain' });
	await wax.check();
	await page.getByRole('button', { name: 'Change reminder: Wax every 300 km, Chain' }).click();
	await page.getByRole('radio', { name: 'Lube' }).click();
	await page.getByRole('textbox', { name: /Distance/ }).fill('150');
	await page.getByRole('button', { name: 'Change reminder', exact: true }).click();
	await expect(page.getByRole('checkbox', { name: 'Lube every 150 km Chain' })).toBeChecked();
	await expect(wax).not.toBeChecked();

	await page.getByRole('button', { name: /^Add bike/ }).click();
	await expect(page.getByText('Grinder added')).toBeVisible();
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(
		rules
			.map((r) => [r.kind, r.interval_source, r.interval_distance ?? r.interval_days])
			.sort((a, b) => String(a[0]).localeCompare(String(b[0])))
	).toEqual([
		['hub_service', 'own', 8_000_000],
		['lube', 'own', 150_000],
		['replace', 'own', 9_000_000]
	]);
});

test('picks reminders from a list at the part on wide screens', async ({
	page,
	user,
	isMobile
}) => {
	test.skip(isMobile, 'Phones have a page for it.');
	await page.goto('/bikes/new');
	await page.getByLabel('Name').fill('Grinder');

	// Two reminders: the first one and how many more.
	const wheel = remindMe(page, 'Front wheel');
	await wheel.button.click();
	await wheel.list.getByRole('checkbox', { name: /^Truing every/ }).check();
	await wheel.list.getByRole('checkbox', { name: /^Hub service every 10,000 km/ }).check();
	await expect(wheel.button).toHaveText('Truing every 3,200 km +1');

	// The hub gets an interval of its own. Esc leads back to the list first.
	const change = wheel.list.getByRole('button', { name: /^Change interval: Hub service/ });
	await change.click();
	await expect(wheel.list.getByRole('radio', { name: /^Our recommendation/ })).toBeFocused();
	await page.keyboard.press('Escape');
	await expect(wheel.list.getByRole('checkbox', { name: /^Hub service/ })).toBeFocused();
	await change.click();
	await wheel.list.getByRole('radio', { name: /^Your own/ }).check();
	await wheel.list.getByRole('textbox', { name: /Distance/ }).fill('8000');
	await wheel.list.getByRole('button', { name: 'Done' }).click();
	await expect(
		wheel.list.getByRole('checkbox', { name: 'Hub service every 8,000 km Front wheel' })
	).toBeChecked();

	// The day of the last service opens on top of the list and leaves it open.
	await wheel.list.getByRole('button', { name: /^Hub service .*last service: Never/ }).click();
	const day = page.getByRole('dialog', { name: /^Last service: Hub service/ });
	await pickDay(page, dayInput(hoursAgo(24 * 14)));
	await day.getByRole('button', { name: 'Done' }).click();
	await expect(day).toHaveCount(0);
	await expect(wheel.list.getByRole('button', { name: /last service: Never/ })).toHaveCount(1);
	await page.keyboard.press('Escape');
	await expect(wheel.list).toHaveCount(0);
	await expect(wheel.button).toBeFocused();

	// Nothing is usual for the bottom bracket: ticking asks for the interval first.
	const bracket = remindMe(page, 'Bottom bracket');
	await bracket.button.click();
	const replace = bracket.list.getByRole('checkbox', { name: /^Replace/ });
	await replace.click();
	await bracket.list.getByRole('button', { name: 'Back' }).click();
	await expect(replace).not.toBeChecked();
	await replace.click();
	await bracket.list.getByRole('button', { name: 'Done' }).click();
	await expect(bracket.list.getByRole('alert')).toBeVisible();
	await bracket.list.getByRole('textbox', { name: /Distance/ }).fill('9000');
	// Saves the interval, not the bike.
	await page.keyboard.press('Control+Enter');
	await expect(replace).toBeChecked();
	await bracket.list.getByRole('button', { name: 'Done' }).click();
	await expect(bracket.button).toHaveText('Replace every 9,000 km');

	// Lube takes the place of wax.
	const chain = remindMe(page, 'Chain');
	await pick(page, isMobile, 'Wax every 300 km', 'Chain');
	await chain.button.click();
	await chain.list.getByRole('checkbox', { name: /^Lube/ }).click();
	await chain.list.getByRole('textbox', { name: /Distance/ }).fill('150');
	await page.keyboard.press('Enter');
	await expect(chain.list.getByRole('checkbox', { name: /^Wax/ })).not.toBeChecked();
	await chain.list.getByRole('button', { name: 'Done' }).click();
	await expect(chain.button).toHaveText('Lube every 150 km');

	await page.getByRole('button', { name: /^Add bike/ }).click();
	await expect(page.getByText('Grinder added')).toBeVisible();
	const rules = ok(await user.api.GET('/v1/service-rules')).items;
	expect(rules.map((r) => [r.kind, r.interval_source]).sort()).toEqual([
		['hub_service', 'own'],
		['lube', 'own'],
		['replace', 'own'],
		['truing', 'partcycle']
	]);
});
