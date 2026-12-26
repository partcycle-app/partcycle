import type { Locator, Page } from '@playwright/test';

/** Where a form of the part page opens: a sheet on phones, the pane on wide screens. */
export function partForm(page: Page, isMobile: boolean, name?: string): Locator {
	return isMobile ? page.getByRole('dialog', { name }) : page.getByRole('complementary');
}
