import { expect, test } from './support/fixtures.ts';

test('the screen is never empty while the page changes', async ({ page, user: _user }) => {
	await page.goto('/');
	await expect(page.getByRole('main')).toBeVisible();

	// Stops the fade at several moments and adds up how much of both pages shows.
	const shown = page.evaluate(
		() =>
			new Promise<number[]>((resolve) => {
				const start = document.startViewTransition.bind(document);
				document.startViewTransition = (update) => {
					const transition = start(update);
					void transition.ready.then(() => {
						const root = document.documentElement;
						const fades = root.getAnimations({ subtree: true });
						const opacity = (picture: string): number =>
							Number(getComputedStyle(root, `::view-transition-${picture}(root)`).opacity);
						const sums = [20, 60, 80, 120, 180].map((time) => {
							for (const fade of fades) {
								fade.pause();
								fade.currentTime = time;
							}
							return opacity('old') + opacity('new');
						});
						for (const fade of fades) {
							fade.finish();
						}
						resolve(sums);
					});
					return transition;
				};
			})
	);
	await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Parts' }).click();

	for (const sum of await shown) {
		expect(sum).toBeCloseTo(1, 1);
	}
	await expect(page).toHaveURL(/\/parts$/);
});
