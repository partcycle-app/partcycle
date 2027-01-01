import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { shapes } from '../part-icon/shapes.js';
import { iconOf } from './icons.js';

const component = readFileSync(new URL('service-icon.svelte', import.meta.url), 'utf8');

describe('service icons', () => {
	const names = Object.values(iconOf).filter((icon) => typeof icon === 'string');

	it.each(names)('%s has the shapes of design/icons', (name) => {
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
