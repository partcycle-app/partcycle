import { expect, test } from './support/fixtures.ts';
import { bikeWithChain } from './support/seed.ts';

test('no page asks for the same thing twice', async ({ page, user }) => {
	const { bike, chain } = await bikeWithChain(user.api);
	let asked: string[] = [];
	page.on('request', (request) => {
		if (request.method() === 'GET' && request.url().includes('/v1/')) {
			asked.push(request.url());
		}
	});
	for (const path of ['/', `/bikes/${bike.id}`, `/parts/${chain.id}`, '/parts', '/rides']) {
		asked = [];
		await page.goto(path);
		await expect(page.getByRole('main').getByRole('heading').first()).toBeVisible();
		await page.waitForLoadState('networkidle');
		expect(asked.length, path).toBeGreaterThan(0);
		expect(
			asked.filter((url, index) => asked.indexOf(url) !== index),
			path
		).toEqual([]);
	}
});

test('a part and its forms do not wait for the profile', async ({ page, user }) => {
	const { chain } = await bikeWithChain(user.api);
	const part = `/v1/components/${chain.id}`;
	for (const [path, wanted] of [
		[`/parts/${chain.id}`, [part, `${part}/services`, `${part}/usage-history`]],
		[`/parts/${chain.id}/service`, [part, '/v1/service-rules', '/v1/component-types']],
		[`/parts/${chain.id}/edit`, [part, '/v1/catalog/items']]
	] as const) {
		const asked = wanted.map((pathname) =>
			page.waitForRequest((request) => new URL(request.url()).pathname === pathname)
		);
		// Answers only once the page has asked for all of its own.
		await page.route('**/v1/users/me', async (route) => {
			await Promise.all(asked);
			await route.continue();
		});
		await page.goto(path);
		await expect(page.getByRole('heading').first()).toBeVisible();
		await page.unroute('**/v1/users/me');
	}
});
