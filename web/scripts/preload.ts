// Lets the browser load early what the opened page needs. Part of `pnpm build`:
// changes build/index.html, before headers.ts reads its inline scripts.
//
// On its own, the browser finds out step by step: the page names the scripts
// that start the app, those name the scripts of the opened route, and only
// these ask the API. Every step costs a trip to the server and back.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** Vite's build manifest: source file to built file. */
export type Manifest = Record<string, { file: string; imports?: string[] }>;

/** A route: its id, e.g. `/(app)/bikes/[id]`, and its nodes, layouts included. */
export interface Route {
	id: string;
	nodes: number[];
}

const nodesDir = '.svelte-kit/generated/build/client-optimized/nodes';

/** The routes from the `dictionary` in SvelteKit's generated app.js. */
export function readRoutes(app: string): Route[] {
	const block = /export const dictionary = \{([\s\S]*?)\};/.exec(app)?.[1] ?? '';
	const routes = [...block.matchAll(/"([^"]+)": \[~?(\d+)(?:,\[([\d,]*)\])?/g)].map(
		([, id = '', page = '', layouts = '']) => ({
			id,
			nodes: [...layouts.split(',').filter((node) => node !== ''), page].map(Number)
		})
	);
	if (routes.length === 0) {
		throw new Error('No routes in the generated app.js; did SvelteKit change its format?');
	}
	return routes;
}

/** A pattern for the addresses of a route. */
export function pattern(id: string): string {
	const path = id.replaceAll(/\/\([^)]+\)/g, '').replaceAll(/\[[^\]]+\]/g, '([^/]+)');
	return `^${path}/?$`;
}

/** The built file of a source and everything it imports, in this order. */
function filesOf(manifest: Manifest, source: string, seen = new Set<string>()): Set<string> {
	const chunk = manifest[source];
	if (chunk === undefined) {
		throw new Error(`${source} is not in the build manifest`);
	}
	if (!seen.has(chunk.file)) {
		seen.add(chunk.file);
		for (const other of chunk.imports ?? []) {
			filesOf(manifest, other, seen);
		}
	}
	return seen;
}

const bikes = '/v1/bikes?status=all&limit=200';
const parts = '/v1/components?status=all&limit=200';
const rules = '/v1/service-rules';
const types = '/v1/component-types';
const templates = '/v1/service-rule-templates';
const lubricants = '/v1/catalog/items?type=lubricant&limit=200';
const sealants = '/v1/catalog/items?type=sealant&limit=200';

/** What every page behind the sign-in asks for: `load` of routes/(app)/+layout.ts. */
const ofLayout = ['/v1/users/me', '/v1/integrations'];

/**
 * What the pages that apps are opened with ask for as well, whatever the width
 * of the screen. `{id}` is the one in the address. These must be the very
 * requests of their `load`, or they are made in vain: e2e/preload.spec.ts checks.
 */
const ofPage: Record<string, string[]> = {
	'/(app)': [
		bikes,
		parts,
		rules,
		'/v1/activity-conflicts/count',
		'/v1/activity-conflicts?limit=5',
		'/v1/activities?limit=5'
	],
	'/(app)/bikes/[id]': [
		'/v1/bikes/{id}',
		rules,
		types,
		templates,
		'/v1/bikes/{id}/log?limit=20',
		'/v1/activities?bike_id={id}&limit=1',
		lubricants,
		sealants
	],
	'/(app)/parts': [bikes, parts, rules, templates],
	'/(app)/parts/[id]': [
		'/v1/components/{id}',
		bikes,
		parts,
		rules,
		types,
		templates,
		lubricants,
		sealants,
		'/v1/service-rule-templates?component_id={id}',
		'/v1/components/{id}/services?limit=200',
		'/v1/components/{id}/measurements?limit=200',
		'/v1/components/{id}/mounts?limit=200',
		'/v1/components/{id}/usage-history'
	]
};

/** What a page asks the API for as soon as it is opened. */
function requestsOf(id: string): string[] {
	return id.startsWith('/(app)') ? [...ofLayout, ...(ofPage[id] ?? [])] : [];
}

/**
 * Runs in the browser. The scripts have a low priority: those that start the app
 * go first. The answers wait in `window.early` for src/lib/api/early.ts. Links
 * with `rel="preload"` would be shorter, but Safari then asks twice, or shows an
 * old answer after the sign-in.
 */
const inlineScript = (api: string, files: string[], routes: unknown[]): string => `
			(() => {
				const files = ${JSON.stringify(files)};
				const routes = ${JSON.stringify(routes)};
				for (const [path, requests, scripts] of routes) {
					const match = new RegExp(path).exec(location.pathname);
					if (match === null) continue;
					window.early = new Map(
						requests.map((request) => {
							const url = ${JSON.stringify(api)} + request.replaceAll('{id}', match[1]);
							// Nobody may ever ask for it: a failure is no error then.
							const answer = fetch(url, { credentials: 'include' }).catch(() => undefined);
							return [new URL(url, location.href).href, answer];
						})
					);
					for (const script of scripts)
						document.head.append(
							Object.assign(document.createElement('link'), {
								rel: 'modulepreload',
								href: '/_app/immutable/' + files[script] + '.js',
								fetchPriority: 'low'
							})
						);
					return;
				}
			})();
		`;

/** The page with everything in place; `apiUrl` is empty if the API has the same address. */
export function withPreloads(
	html: string,
	routes: Route[],
	manifest: Manifest,
	apiUrl: string
): string {
	const files: string[] = [];
	const table = routes
		// As in SvelteKit, `/bikes/new` comes before `/bikes/[id]`.
		.toSorted((a, b) => Number(a.id.includes('[')) - Number(b.id.includes('[')))
		.map(({ id, nodes }) => {
			const needed = new Set<string>();
			for (const node of nodes) {
				filesOf(manifest, `${nodesDir}/${String(node)}.js`, needed);
			}
			const indices = [...needed]
				// Already named by the page itself.
				.filter((file) => !html.includes(file))
				.map((file) => {
					const name = file.replace(/^_app\/immutable\/(.*)\.js$/, '$1');
					const known = files.indexOf(name);
					return known === -1 ? files.push(name) - 1 : known;
				});
			return [pattern(id), requestsOf(id), indices];
		});
	const api = apiUrl.replace(/\/$/, '');

	// Before the script, and for pages that ask for nothing at first.
	const connect =
		api === ''
			? ''
			: `<link rel="preconnect" href="${new URL(api).origin}" crossorigin="use-credentials" />\n\t\t`;

	// Styles in the head hold back the start screen, which does not need them.
	// After it, they only hold back what follows: the script that starts the app.
	const [styles] = /\s*<link[^>]* rel="stylesheet">/.exec(html) ?? [];
	const start = '<div style="display: contents">';
	if (styles === undefined || !html.includes(start) || !html.includes('<!-- preloads -->')) {
		throw new Error('The built page looks different than expected, see scripts/preload.ts');
	}
	return html
		.replace(styles, '')
		.replace(start, () => `${styles.trim()}\n\t\t${start}`)
		.replace(
			'<!-- preloads -->',
			() => `${connect}<script>${inlineScript(api, files, table)}</script>`
		);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
	const page = 'build/index.html';
	const app = '.svelte-kit/generated/build/client-optimized/app.js';
	const manifest = '.svelte-kit/output/client/.vite/manifest.json';
	writeFileSync(
		page,
		withPreloads(
			readFileSync(page, 'utf8'),
			readRoutes(readFileSync(app, 'utf8')),
			JSON.parse(readFileSync(manifest, 'utf8')) as Manifest,
			process.env.VITE_API_URL ?? ''
		)
	);
}
