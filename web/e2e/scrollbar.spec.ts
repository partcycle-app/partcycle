import { expect, test } from './support/fixtures.ts';
import { bikeWithChain, hoursAgo, importRides } from './support/seed.ts';

test('the scrollbar grows under the mouse and moves the page', async ({ page, user, isMobile }) => {
	await bikeWithChain(user.api);
	await importRides(
		user.api,
		Array.from({ length: 24 }, (_, i) => ({
			name: `Ride ${String(i)}`,
			start: hoursAgo(5 + i * 24),
			minutes: 60,
			kmh: 25
		}))
	);
	await page.goto('/rides');
	if (isMobile) {
		// Touch screens keep their own.
		await expect(page.getByRole('link', { name: /Ride 0/ })).toBeVisible();
		await expect(page.locator('[data-scrollbar]')).toBeHidden();
		return;
	}
	const pane = page.getByRole('complementary');
	await expect(pane.getByRole('heading', { name: 'Ride 0' })).toBeVisible();

	// Beside the pane, not over it.
	const track = page.locator('[data-scrollbar].z-30');
	const thumb = track.locator('div');
	await expect(track).toBeVisible();
	const box = await track.boundingBox();
	const paneBox = await pane.boundingBox();
	expect((box?.x ?? 0) + (box?.width ?? 0)).toBeCloseTo(paneBox?.x ?? -1, 0);

	const width = async (): Promise<number> => (await thumb.boundingBox())?.width ?? 0;
	expect(await width()).toBe(4);
	await thumb.hover();
	await expect.poll(width).toBe(8);

	const top = (): Promise<number> => page.evaluate(() => window.scrollY);
	expect(await top()).toBe(0);
	await page.mouse.down();
	await page.mouse.move(box?.x ?? 0, 700, { steps: 4 });
	await page.mouse.up();
	const end = await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight);
	expect(await top()).toBeCloseTo(end, 0);

	// A click above the thumb goes back up.
	await page.mouse.click((box?.x ?? 0) + 6, 8);
	await expect.poll(top).toBeLessThan(5);
});
