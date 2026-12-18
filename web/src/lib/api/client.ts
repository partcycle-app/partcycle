import createClient from 'openapi-fetch';
import type { paths } from './schema';

/**
 * Typed client for the flint API. Paths, parameters and bodies come from
 * docs/openapi.json (`pnpm api:types` regenerates them).
 *
 * The app is served from the same origin as the API (the dev server proxies
 * `/v1`), so the HttpOnly session cookie goes along with every request.
 */
export const api = createClient<paths>({ baseUrl: '', credentials: 'same-origin' });
