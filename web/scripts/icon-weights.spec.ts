import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';
import { withUsedWeights } from './icon-weights';

const icon = readFileSync(
	createRequire(import.meta.url)
		.resolve('phosphor-svelte/package.json')
		.replace('package.json', 'lib/HouseIcon.svelte'),
	'utf8'
);

describe('withUsedWeights', () => {
	const weights = (source: string | null): string[] =>
		[...(source ?? '').matchAll(/weight === "(\w+)"/g)].map(([, weight = '']) => weight);

	it('keeps the weights in use and their paths', () => {
		const slim = withUsedWeights(icon);
		expect(weights(slim)).toEqual(['bold', 'fill', 'regular']);
		expect(slim?.match(/<path /g)).toHaveLength(3);
		expect(slim).toContain('{:else}');
	});

	it('does not touch what it does not know', () => {
		expect(withUsedWeights('<svg></svg>')).toBeNull();
	});
});
