import { test as base, expect } from '@playwright/test';
import createClient, { type Client } from 'openapi-fetch';
import type { components, paths } from '../../src/lib/api/schema';
import { apiUrl, webUrl } from './env.ts';
import { loginCode } from './mailpit.ts';

export { expect };

export type Api = Client<paths>;
export type Schemas = components['schemas'];

/** A fresh account, signed in through the API. */
export interface User {
	email: string;
	/** Typed API client with the user's session, for setting up data. */
	api: Api;
}

/** A new address per test, so tests can run in parallel on one database. */
export function freshEmail(): string {
	return `e2e-${crypto.randomUUID()}@example.com`;
}

/** Signs in through the API (code from Mailpit) and returns the session token. */
async function signIn(email: string): Promise<string> {
	const anonymous = createClient<paths>({ baseUrl: apiUrl });
	const sent = await anonymous.POST('/v1/login-codes', { body: { email } });
	if (sent.data === undefined) {
		throw new Error(`login code request failed: ${String(sent.response.status)}`);
	}
	const code = await loginCode(email);
	const session = await anonymous.POST('/v1/sessions', {
		body: { login_code_id: sent.data.id, code, unit_system: 'metric' }
	});
	if (typeof session.data?.token !== 'string') {
		throw new Error(`sign-in failed: ${String(session.response.status)}`);
	}
	return session.data.token;
}

/** How Chromium and WebKit say that the page was left before the answer came. */
const cancelled = ['net::ERR_ABORTED', 'Load request cancelled'];
/** How WebKit names a request that a test dropped itself with `route.abort()`. */
const droppedByTest = 'Blocked by Web Inspector';
/**
 * What WebKit's scripts see of such a request. A request that really fails
 * shows up as a failed request or a 404 as well.
 */
const cancelledInScript = /^(?:TypeError: )?(?:Load failed|Importing a module script failed\.)$/;

export const test = base.extend<{ user: User; noErrors: undefined }>({
	// Every test fails on a script error, a missing file or a server error,
	// even when the screen looked right. Other 4xx answers are part of the
	// flows (signed out, wrong code), and the browser logs every failed
	// request to the console, so those messages are left out.
	noErrors: [
		async ({ page, browserName }, use) => {
			const errors: string[] = [];
			const wasLeft = (message: string): boolean =>
				browserName === 'webkit' && cancelledInScript.test(message);
			page.on('console', (message) => {
				if (
					message.type() === 'error' &&
					!message.text().startsWith('Failed to load resource') &&
					!wasLeft(message.text())
				) {
					errors.push(`console: ${message.text()}`);
				}
			});
			page.on('pageerror', (error) => {
				if (!wasLeft(error.message)) {
					errors.push(`page: ${error.message}`);
				}
			});
			page.on('requestfailed', (request) => {
				const reason = request.failure()?.errorText ?? '';
				// Leaving a page cancels the requests it still had running.
				if (!cancelled.includes(reason) && reason !== droppedByTest) {
					errors.push(`failed: ${request.method()} ${request.url()} ${reason}`);
				}
			});
			page.on('response', (response) => {
				if (response.status() >= 500 || response.status() === 404) {
					errors.push(
						`${String(response.status())} ${response.request().method()} ${response.url()}`
					);
				}
			});
			await use(undefined);
			expect(errors).toEqual([]);
		},
		{ auto: true }
	],
	// Signed in through the API; the browser gets the same session cookie, so
	// pages open signed in.
	user: async ({ context }, use) => {
		const email = freshEmail();
		const token = await signIn(email);
		await context.addCookies([
			{ name: 'partcycle_session', value: token, url: webUrl, httpOnly: true, sameSite: 'Lax' }
		]);
		const api = createClient<paths>({
			baseUrl: apiUrl,
			headers: { Authorization: `Bearer ${token}` }
		});
		await use({ email, api });
	}
});

/** The data of a successful call, or a failed test with the problem. */
export function ok<T>(result: { data?: T; error?: unknown; response: Response }): T {
	if (result.data === undefined) {
		throw new Error(
			`${result.response.url} failed with ${String(result.response.status)}: ${JSON.stringify(result.error)}`
		);
	}
	return result.data;
}
