// Writes build/_headers, the response headers of the web app on Cloudflare
// (https://developers.cloudflare.com/workers/static-assets/headers/). Part of
// `pnpm build`: the policy names the inline scripts of the built page.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** The headers for a page; `apiUrl` is empty if the API has the same address. */
export function headersFile(html: string, apiUrl: string): string {
	const scripts = [...html.matchAll(/<script>(.*?)<\/script\b[^>]*>/gis)].map(([, code = '']) => {
		const hash = createHash('sha256').update(code).digest('base64');
		return `'sha256-${hash}'`;
	});
	const api = apiUrl === '' ? [] : [new URL(apiUrl).origin];
	const policy = {
		'default-src': ["'self'"],
		// WebAssembly for reading a Strava export, no eval of JavaScript.
		'script-src': ["'self'", "'wasm-unsafe-eval'", ...scripts],
		// The start screen in app.html and styles set by components.
		'style-src': ["'self'", "'unsafe-inline'"],
		'img-src': ["'self'", 'data:', 'blob:'],
		// Vite puts small font files into the stylesheet.
		'font-src': ["'self'", 'data:'],
		'connect-src': ["'self'", ...api],
		'object-src': ["'none'"],
		'base-uri': ["'none'"],
		'form-action': ["'self'"],
		'frame-ancestors': ["'none'"]
	};
	const csp = Object.entries(policy)
		.map(([name, sources]) => [name, ...sources].join(' '))
		.join('; ');
	return `/*
  Content-Security-Policy: ${csp}
  Cross-Origin-Opener-Policy: same-origin
  Permissions-Policy: camera=(), geolocation=(), microphone=()
  Referrer-Policy: strict-origin-when-cross-origin
  Strict-Transport-Security: max-age=31536000
  X-Content-Type-Options: nosniff
/_app/immutable/*
  Cache-Control: public, max-age=31536000, immutable
`;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
	const html = readFileSync('build/index.html', 'utf8');
	writeFileSync('build/_headers', headersFile(html, process.env.VITE_API_URL ?? ''));
}
