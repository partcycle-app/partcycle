/** Waits shorter than this show nothing; an indicator would only flicker. */
export const showAfter = 300;
/** Waits longer than this say so (docs/design-system.md, "Loading"). */
export const slowAfter = 10_000;

/**
 * `current` turns true once `active()` has been true for `ms` without a
 * break, and false as soon as it ends. Call it while a component starts.
 */
export function delayed(active: () => boolean, ms = showAfter): { readonly current: boolean } {
	const on = $derived(active());
	let shown = $state(false);
	$effect(() => {
		if (!on) {
			return;
		}
		const timer = setTimeout(() => {
			shown = true;
		}, ms);
		return () => {
			clearTimeout(timer);
			shown = false;
		};
	});
	return {
		get current() {
			return on && shown;
		}
	};
}
