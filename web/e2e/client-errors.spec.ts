import type { Page, Request } from '@playwright/test';
import { expect, test as base } from './support/fixtures.ts';

// The errors are on purpose here.
const test = base.extend({ noErrors: ({ baseURL: _ }, use) => use(undefined) });

function reports(page: Page): Promise<Request> {
	return page.waitForRequest(
		(request) => request.url().endsWith('/v1/client-errors') && request.method() === 'POST'
	);
}

/** Serves `code` instead of the app's files at `url`. */
async function replace(page: Page, url: string, code: string): Promise<void> {
	await page.route(url, (route) => route.fulfill({ contentType: 'text/javascript', body: code }));
}

test('reports an error of a script, also without a session', async ({ page }) => {
	await page.goto('/sign-in?from=somewhere');
	await expect(page.getByText('Sign in with a code.')).toBeVisible();
	await replace(page, '**/_app/broken.js', "setTimeout(() => { throw new TypeError('oops'); });");
	const reported = reports(page);
	await page.addScriptTag({ url: '/_app/broken.js' });

	const request = await reported;
	expect(request.postDataJSON()).toMatchObject({
		name: 'TypeError',
		message: 'oops',
		stack: expect.stringContaining('/_app/broken.js:1:'),
		page: '/sign-in'
	});
	expect((await request.response())?.status()).toBe(204);
});

test('reports a page that breaks while it opens', async ({ page, user }) => {
	expect(user.email).toContain('@');
	await page.goto('/');
	await expect(page.getByRole('heading', { name: 'Garage' })).toBeVisible();
	await replace(page, '**/_app/immutable/nodes/*.js', "throw new TypeError('oops');");
	const reported = reports(page);
	await page.getByRole('link', { name: 'Rides', exact: true }).click();

	await expect(page.getByRole('heading', { name: 'This page could not be loaded' })).toBeVisible();
	const request = await reported;
	expect(request.postDataJSON()).toMatchObject({ message: 'oops', page: '/(app)/rides' });
	expect((await request.response())?.status()).toBe(204);
});
