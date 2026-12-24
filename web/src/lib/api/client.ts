import createClient from 'openapi-fetch';
import { toProblem, type Problem } from './problem.js';
import type { paths } from './schema';

/**
 * Typed client for the PartCycle API. Paths, parameters and bodies come from
 * docs/openapi.json (`pnpm api:types` regenerates them).
 *
 * The app is served from the same origin as the API (the dev server proxies
 * `/v1`), so the HttpOnly session cookie goes along with every request.
 */
export const api = createClient<paths>({ baseUrl: '', credentials: 'same-origin' });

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
