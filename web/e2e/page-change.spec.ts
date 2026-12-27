import { expect, test } from './support/fixtures.ts';

test('the page changes without a flash', async ({ page, user: _user }) => {
	await page.goto('/');
	await expect(page.getByRole('main')).toBeVisible();

	// Stops the fade at several moments and adds up how much of both pages shows.
	const shown = page.evaluate(
		() =>
			new Promise<{ sums: number[]; without: string }>((resolve) => {
				const start = document.startViewTransition.bind(document);
				document.startViewTransition = (update) => {
					const transition = start(update);
					void transition.ready.then(() => {
						const root = document.documentElement;
						const fades = root.getAnimations({ subtree: true });
						const opacity = (picture: string): string =>
							getComputedStyle(root, `::view-transition-${picture}(root)`).opacity;
						const sums = [20, 60, 80, 120, 180].map((time) => {
							for (const fade of fades) {
								fade.pause();
								fade.currentTime = time;
							}
							return Number(opacity('old')) + Number(opacity('new'));
						});
						for (const fade of fades) {
							fade.cancel();
						}
						resolve({ sums, without: opacity('old') });
					});
					return transition;
				};
			})
	);
	await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Parts' }).click();

	const { sums, without } = await shown;
	// Less is an empty screen in between.
	for (const sum of sums) {
		expect(sum).toBeCloseTo(1, 1);
	}
	// Chrome may drop the animations before the pictures. An old page that comes
	// back then adds its light to the new one.
	expect(without).toBe('0');
	await expect(page).toHaveURL(/\/parts$/);
});
