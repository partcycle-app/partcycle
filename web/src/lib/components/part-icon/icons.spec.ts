import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { iconOf } from './icons.js';

/** Shapes only: every `d` and number, without how the file is formatted. */
function shapes(source: string): string[] {
	return Array.from(source.matchAll(/<(?:path|circle|rect|ellipse|line)\b[^>]*>/g), ([tag]) =>
		tag
			.replace(/\s*\/?>$/, '')
			.split(/\s+(?=[a-z-]+=)/)
			.sort()
			.join(' ')
	);
}

const component = readFileSync(new URL('part-icon.svelte', import.meta.url), 'utf8');

describe('part icons', () => {
	const names = new Set(Object.values(iconOf).filter((name) => name !== 'bike'));

	it.each([...names])('%s has the shapes of design/icons', (name) => {
		const file = new URL(`../../../../../design/icons/${name}.svg`, import.meta.url);
		// The last branch is a plain `{:else}`, marked with a comment.
		const start = Math.max(
			component.indexOf(`icon === '${name}'}`),
			component.indexOf(`<!-- ${name} -->`)
		);
		const end = component.indexOf('{', start + 1);
		expect(start).toBeGreaterThan(-1);
		expect(shapes(component.slice(start, end))).toEqual(shapes(readFileSync(file, 'utf8')));
	});
});
