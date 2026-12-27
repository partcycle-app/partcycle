import { expect, test } from './support/fixtures.ts';

test('the page changes without a flash', async ({ page, user: _user }) => {
	await page.goto('/');
	await expect(page.getByRole('main')).toBeVisible();

	// Stops the fade at several moments, then takes the animations away.
	const shown = page.evaluate(
		() =>
			new Promise<Record<'old' | 'new', string>[]>((resolve) => {
				const start = document.startViewTransition.bind(document);
				document.startViewTransition = (update) => {
					const transition = start(update);
					void transition.ready.then(() => {
						const root = document.documentElement;
						const fades = root.getAnimations({ subtree: true });
						const opacity = (picture: string): string =>
							getComputedStyle(root, `::view-transition-${picture}(root)`).opacity;
						const both = () => ({ old: opacity('old'), new: opacity('new') });
						const moments = [0, 60, 120].map((time) => {
							for (const fade of fades) {
								fade.pause();
								fade.currentTime = time;
							}
							return both();
						});
						for (const fade of fades) {
							fade.cancel();
						}
						resolve([...moments, both()]);
					});
					return transition;
				};
			})
	);
	await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Parts' }).click();

	const moments = await shown;
	// The new page is there all the time, or the screen could be empty.
	expect(moments.map((moment) => moment.new)).toEqual(['1', '1', '1', '1']);
	// The old one starts in full. Chrome may drop its animation before the
	// picture; it must not come back then.
	expect(moments.at(0)?.old).toBe('1');
	expect(moments.at(-1)?.old).toBe('0');
	await expect(page).toHaveURL(/\/parts$/);
});
