// Leaves the icon weights that the app never shows out of the build. Each icon
// of phosphor-svelte holds its paths for all six weights, and the bundler
// cannot tell which ones are used.
import type { Plugin } from 'vite';

/** Weights in use. Others show an empty icon and log an error, which fails the e2e tests. */
const used = new Set(['regular', 'bold', 'fill']);

/** An icon without the weights that are not used; `null` if it is not an icon as expected. */
export function withUsedWeights(source: string): string | null {
	const block = /\{#if weight === "bold"\}[\s\S]*?(?=\{:else\}|\{\/if\}\s*<\/svg>)/.exec(source);
	if (block === null) {
		return null;
	}
	const kept = [
		...block[0].matchAll(/weight === "(\w+)"\}([\s\S]*?)(?=\{:else if|\{#if weight|$)/g)
	].filter(([, weight = '']) => used.has(weight));
	if (kept.length !== used.size) {
		return null;
	}
	const branches = kept.map(
		([, weight = '', paths = ''], i) =>
			`${i === 0 ? '{#if' : '{:else if'} weight === "${weight}"}${paths}`
	);
	return source.replace(block[0], () => branches.join(''));
}

export function iconWeights(): Plugin {
	return {
		name: 'partcycle:icon-weights',
		// Before the Svelte compiler.
		enforce: 'pre',
		transform: {
			filter: { id: /\/phosphor-svelte\/lib\/(?!IconContext)\w+\.svelte$/ },
			handler(source) {
				const code = withUsedWeights(source);
				if (code === null) {
					// An update of the package changed its files: better noticed here
					// than by icons that grow again.
					this.error('Unknown icon format, see scripts/icon-weights.ts');
				}
				return { code, map: null };
			}
		}
	};
}
