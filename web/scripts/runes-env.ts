import type { Environment } from 'vitest/runtime';

/**
 * Vitest in Node, with Svelte compiled for the browser: state, derived values
 * and effects work as in the app. There is no DOM.
 */
export default {
	name: 'runes',
	viteEnvironment: 'client',
	setup: () => ({ teardown: () => undefined })
} satisfies Environment;
