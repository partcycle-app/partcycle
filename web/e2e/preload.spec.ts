import type { Page } from '@playwright/test';
import { expect, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

// scripts/preload.ts writes into the page what to load early.

/** What a page asks the API for while it opens, sorted. */
async function requestsOf(page: Page, path: string): Promise<string[]> {
	const asked: string[] = [];
	const note = (request: { method(): string; url(): string }): void => {
		if (request.method() === 'GET' && request.url().includes('/v1/')) {
			asked.push(request.url());
		}
	};
	page.on('request', note);
	await page.goto(path);
	await expect(page.getByRole('main').getByRole('heading').first()).toBeVisible();
	await page.waitForLoadState('networkidle');
	page.off('request', note);
	return asked.sort();
}

test('pages ask early for nothing but what they need', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	// The same app, but it never finds the early answers: it asks for everything
	// by itself as well.
	const deaf = await page.context().newPage();
	await deaf.addInitScript(() => {
		Object.defineProperty(window, 'early', {
			get: () => undefined,
			set: (answers: Map<string, Promise<Response | undefined>>) => {
				// Chromium counts a request as open until someone reads the answer.
				for (const answer of answers.values()) {
					void answer.then((response) => response?.text());
				}
				Object.assign(window, { asked: [...answers.keys()] });
			}
		});
	});
	for (const path of ['/', `/bikes/${bike.id}`, '/parts', `/parts/${chain.id}`, '/rides']) {
		const all = await requestsOf(deaf, path);
		const early = await deaf.evaluate(() => Reflect.get(window, 'asked') as string[]);
		expect(early.length, path).toBeGreaterThan(1);
		const twice = all.filter((url, index) => all.indexOf(url) !== index);
		expect(twice, `${path}: needs what was asked early`).toEqual(early.sort());

		const once = [...new Set(all)];
		expect(await requestsOf(page, path), `${path}: takes the early answers`).toEqual(once);
	}
});

test('the sign-in asks the API for nothing', async ({ page }) => {
	let asked = 0;
	page.on('request', (request) => {
		asked += request.url().includes('/v1/') ? 1 : 0;
	});
	await page.goto('/sign-in');
	await expect(page.getByRole('button', { name: 'Send code' })).toBeVisible();
	expect(asked).toBe(0);
});

test('the scripts of the opened page load early', async ({ page, user }) => {
	expect(user.email).toBeTruthy();
	await page.goto('/parts/new');
	await expect(page.getByRole('main')).toBeVisible();
	const scripts = await page
		.locator('link[rel="modulepreload"]')
		.evaluateAll((links) => links.map((link) => (link as HTMLLinkElement).href));
	// The app starts with about twenty.
	expect(scripts.length).toBeGreaterThan(40);
	for (const script of scripts) {
		expect((await page.request.get(script)).ok(), script).toBe(true);
	}
});
