import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { iconWeights } from './scripts/icon-weights.ts';
import { appVersion } from './scripts/version.ts';

// Where `pnpm dev` sends API calls. The proxy keeps the API on the same
// origin as the app, so the session cookie works without CORS.
const apiUrl = process.env.API_URL ?? 'http://localhost:8080';

// Specs that need runes as the browser runs them: in the other ones Svelte
// compiles for a server, where effects never run.
const runesSpecs = 'src/**/*.svelte.spec.ts';

export default defineConfig({
	plugins: [
		tailwindcss(),
		iconWeights(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// Every unknown path gets index.html, the router takes it from there.
			adapter: adapter({ fallback: 'index.html', strict: true }),
			version: { name: appVersion(import.meta.dirname) }
		})
	],
	// The worker is a module and loads its WebAssembly by address.
	worker: { format: 'es' },
	server: {
		proxy: {
			'/v1': apiUrl
		}
	},
	test: {
		expect: { requireAssertions: true },
		projects: [
			{
				extends: true,
				test: {
					name: 'logic',
					include: [
						'src/**/*.{test,spec}.{js,ts}',
						'worker/**/*.{test,spec}.ts',
						'backup/**/*.{test,spec}.ts',
						'scripts/**/*.{test,spec}.ts'
					],
					exclude: [runesSpecs],
					environment: 'node'
				}
			},
			{
				extends: true,
				resolve: { conditions: ['browser'] },
				test: {
					name: 'runes',
					include: [runesSpecs],
					environment: './scripts/runes-env.ts'
				}
			}
		]
	}
});
