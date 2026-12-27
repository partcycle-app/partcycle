import type { Page } from '@playwright/test';
import { expect } from './fixtures.ts';

/** What to be reminded of for a part, on wide screens: a button and its window. */
export const remindMe = (page: Page, part: string) => ({
	button: page.getByRole('button', { name: `Remind me, ${part}:` }),
	list: page.getByRole('dialog', { name: `Remind me, ${part}` })
});

/** Ticks a usual reminder, on a phone and on wide screens; `more` is for what comes with it. */
export async function pick(
	page: Page,
	isMobile: boolean,
	title: string,
	part: string,
	more?: () => Promise<void>
): Promise<void> {
	const { button, list } = remindMe(page, part);
	if (!isMobile) {
		await button.click();
	}
	await page.getByRole('checkbox', { name: `${title} ${part}` }).check();
	await more?.();
	if (!isMobile) {
		await list.getByRole('button', { name: 'Done' }).click();
		await expect(button).toContainText(title);
	}
}
