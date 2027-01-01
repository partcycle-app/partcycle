import { describe, expect, it } from 'vitest';
import { pattern, readRoutes, withPreloads, type Manifest } from './preload';

const app = `export const dictionary = {
		"/(app)": [7,[2],[3]],
		"/(app)/bikes/[id]": [8,[2,4],[3]],
		"/(app)/bikes/new": [12,[2],[3]],
		"/sign-in": [25,[6]],
		"/notifications/[id]/snooze": [23]
	};`;

const html = `<head><!-- preloads --><link href="/_app/immutable/entry/start.js" rel="modulepreload">
		<link href="/_app/immutable/assets/0.css" rel="stylesheet"></head>
	<body><div id="boot"></div><div style="display: contents"><script>start()</script></div></body>`;

const nodes = '.svelte-kit/generated/build/client-optimized/nodes';
const manifest: Manifest = {
	shared: { file: '_app/immutable/chunks/shared.js', imports: ['start'] },
	start: { file: '_app/immutable/entry/start.js' },
	...Object.fromEntries(
		[2, 4, 6, 7, 8, 12, 23, 25].map((node) => [
			`${nodes}/${String(node)}.js`,
			{ file: `_app/immutable/nodes/${String(node)}.js`, imports: ['shared'] }
		])
	)
};

/** Runs the script in the page at `pathname`. Returns what it loads. */
function loadedAt(pathname: string, page: string): { scripts: string[]; requests: string[] } {
	const code = page.slice(page.indexOf('<script>') + '<script>'.length, page.indexOf('</script>'));
	const scripts: string[] = [];
	const requests: string[] = [];
	const document = {
		createElement: () => ({}),
		head: { append: ({ href }: { href: string }) => scripts.push(href) }
	};
	const fetch = (url: string): Promise<null> => {
		requests.push(url);
		return Promise.resolve(null);
	};
	const location = { pathname, href: `https://app.example.com${pathname}` };
	// eslint-disable-next-line @typescript-eslint/no-implied-eval, @typescript-eslint/no-unsafe-call -- the script under test
	new Function('window', 'document', 'location', 'fetch', code)({}, document, location, fetch);
	return { scripts, requests };
}

describe('readRoutes', () => {
	it('reads the page and its layouts', () => {
		expect(readRoutes(app).slice(1, 2)).toEqual([{ id: '/(app)/bikes/[id]', nodes: [2, 4, 8] }]);
		expect(readRoutes(app).at(-1)).toEqual({ id: '/notifications/[id]/snooze', nodes: [23] });
	});

	it('fails when there are none', () => {
		expect(() => readRoutes('')).toThrow('No routes');
	});
});

describe('pattern', () => {
	it('fits the addresses of a route', () => {
		expect('/').toMatch(new RegExp(pattern('/(app)')));
		expect('/bikes/1').toMatch(new RegExp(pattern('/(app)/bikes/[id]')));
		expect('/bikes/1/log').not.toMatch(new RegExp(pattern('/(app)/bikes/[id]')));
		expect('/parts/1/edit').toMatch(new RegExp(pattern('/(app)/parts/[id]/[action=action]')));
	});
});

describe('withPreloads', () => {
	const page = withPreloads(html, readRoutes(app), manifest, 'https://api.example.com/');

	it('names the scripts of the opened page, without those that start the app', () => {
		expect(loadedAt('/bikes/new', page).scripts).toEqual([
			'/_app/immutable/nodes/2.js',
			'/_app/immutable/chunks/shared.js',
			'/_app/immutable/nodes/12.js'
		]);
		expect(loadedAt('/nowhere', page)).toEqual({ scripts: [], requests: [] });
	});

	it('asks the API on pages behind the sign-in only', () => {
		expect(loadedAt('/bikes/new', page).requests).toEqual([
			'https://api.example.com/v1/users/me',
			'https://api.example.com/v1/integrations'
		]);
		expect(loadedAt('/bikes/42', page).requests).toContain('https://api.example.com/v1/bikes/42');
		expect(loadedAt('/sign-in', page).requests).toEqual([]);
	});

	it('connects to an API with an address of its own', () => {
		expect(page).toContain('<link rel="preconnect" href="https://api.example.com"');
		expect(withPreloads(html, readRoutes(app), manifest, '')).not.toContain('preconnect');
	});

	it('moves the styles behind the start screen', () => {
		const styles = page.indexOf('rel="stylesheet"');
		expect(styles).toBeGreaterThan(page.indexOf('id="boot"'));
		expect(styles).toBeLessThan(page.indexOf('start()'));
	});

	it('fails when the page looks different', () => {
		expect(() => withPreloads('<html></html>', readRoutes(app), manifest, '')).toThrow(
			'looks different'
		);
	});
});
