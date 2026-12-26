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
