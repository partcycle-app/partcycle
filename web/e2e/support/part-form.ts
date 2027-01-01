import { expect, type Locator, type Page } from '@playwright/test';

/** Where a form of the part page opens: a sheet on phones, the pane on wide screens. */
export function partForm(page: Page, isMobile: boolean, name?: string | RegExp): Locator {
	return isMobile
		? page.getByRole('dialog', name === undefined ? {} : { name })
		: page.getByRole('complementary');
}

/**
 * Waits for the message after saving and for the way back to `path`. The message
 * comes first. Loading another page in between confuses WebKit's history: it
 * lists a page as part of the new document that is gone, and the next way back
 * leaves the app.
 */
export async function expectSaved(page: Page, message: string, path: string): Promise<void> {
	await expect(page.getByText(message)).toBeVisible();
	await expect(page).toHaveURL(path);
}
