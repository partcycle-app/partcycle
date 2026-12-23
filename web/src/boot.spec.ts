import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// The start screen in app.html shows before any stylesheet, so it repeats a few
// colours. They must stay those of the design tokens.
const html = readFileSync(new URL('app.html', import.meta.url), 'utf8');

type Tokens = Record<string, unknown>;

function color(mode: 'light' | 'dark', path: string): string {
	const file = new URL(`../../design/tokens/${mode}.tokens.json`, import.meta.url);
	let node = JSON.parse(readFileSync(file, 'utf8')) as Tokens;
	for (const key of ['color', ...path.split('.')]) {
		node = node[key] as Tokens;
	}
	return (node.$value as { hex: string }).hex.toLowerCase();
}

const names = {
	background: 'background',
	foreground: 'foreground',
	raised: 'raised',
	muted: 'muted',
	frame: 'illustration.frame',
	part: 'illustration.component',
	rim: 'illustration.rim'
};

describe('start screen', () => {
	const rules = {
		light: /\n\s*#boot \{([^}]*)\}/.exec(html)?.[1] ?? '',
		dark: /\[data-theme='dark'\] #boot \{([^}]*)\}/.exec(html)?.[1] ?? ''
	};

	it.each(['light', 'dark'] as const)('uses the %s token colours', (mode) => {
		for (const [name, path] of Object.entries(names)) {
			expect(rules[mode]).toContain(`--${name}: ${color(mode, path)};`);
		}
	});
});
