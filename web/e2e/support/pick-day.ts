import type { Locator, Page } from '@playwright/test';

/** Picks a day ("2026-11-02") in the calendar that is open, by way of its year and month. */
export async function pickDay(page: Page, day: string): Promise<void> {
	const date = new Date(`${day}T00:00`);
	// The innermost: a form has groups too.
	const calendar = page.getByRole('dialog').getByRole('group').last();
	const say = (options: Intl.DateTimeFormatOptions) =>
		new Intl.DateTimeFormat('en-US', options).format(date);

	await calendar.getByRole('button', { name: 'Pick a month' }).click();
	const year = calendar.getByRole('button', { name: 'Back to the days' });
	// Forward too, for a day that is still to come.
	while (((await year.textContent()) ?? '').trim() < day.slice(0, 4)) {
		await calendar.getByRole('button', { name: 'Next year' }).click();
	}
	while (!((await year.textContent()) ?? '').includes(day.slice(0, 4))) {
		await calendar.getByRole('button', { name: 'Year before' }).click();
	}
	await calendar.getByRole('button', { name: say({ month: 'long', year: 'numeric' }) }).click();
	await calendar.getByRole('button', { name: say({ dateStyle: 'full' }) }).click();
}

/** Opens the calendar of a day in a form, picks the day and closes it. */
export async function setDay(page: Page, field: Locator, day: string): Promise<void> {
	await field.click();
	await pickDay(page, day);
	await page.getByRole('button', { name: 'Done', exact: true }).click();
}

/** The same for a day with its time ("2026-11-02T14:30"). */
export async function setMoment(page: Page, field: Locator, moment: string): Promise<void> {
	await field.click();
	await pickDay(page, moment.slice(0, 10));
	await page.getByLabel('Time', { exact: true }).fill(moment.slice(11));
	await page.getByRole('button', { name: 'Done', exact: true }).click();
}
