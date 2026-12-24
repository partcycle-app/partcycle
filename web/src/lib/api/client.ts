import createClient from 'openapi-fetch';
import { toProblem, type Problem } from './problem.js';
import type { paths } from './schema';

/**
 * Where the API runs, from `VITE_API_URL` at build time, without a slash at
 * the end. Empty: at the app's own address (the dev server proxies `/v1`).
 */
export const apiUrl = ((import.meta.env.VITE_API_URL as string | undefined) ?? '').replace(
	/\/$/,
	''
);

/**
 * Typed client for the PartCycle API. Paths, parameters and bodies come from
 * docs/openapi.json (`pnpm api:types` regenerates them).
 *
 * The HttpOnly session cookie goes along with every request, also to an API
 * with an address of its own.
 */
export const api = createClient<paths>({ baseUrl: apiUrl, credentials: 'include' });

/** What openapi-fetch returns for a failed request, as a problem. */
export function problemOf(result: { error?: unknown; response: Response }): Problem {
	return toProblem(result.error, result.response.status);
}

/** A problem for a request that never got a response (offline, DNS, CORS). */
export const offline: Problem = {
	type: 'about:blank',
	title: 'No connection',
	status: 0,
	detail: 'Check your connection and try again.'
};
