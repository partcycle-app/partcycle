/**
 * Creates the demo account in a running API and fills it with example data
 * (scripts/demo/). Started by `make demo` in the repository root, which also
 * runs Postgres, Mailpit, the API and the web app.
 */
import createClient from 'openapi-fetch';
import type { paths } from '../src/lib/api/schema';
import { seedDemo } from './demo/seed.ts';

const apiUrl = process.env.API_URL ?? 'http://localhost:8080';
const mailpitUrl = process.env.MAILPIT_URL ?? 'http://localhost:8025';
const email = process.env.DEMO_EMAIL ?? 'demo@example.com';

/** Signs in like a user does, with the code from the email. */
async function signIn(): Promise<string> {
	const anonymous = createClient<paths>({ baseUrl: apiUrl });
	const sent = await anonymous.POST('/v1/login-codes', { body: { email } });
	if (sent.data === undefined) {
		throw new Error(`No login code: ${JSON.stringify(sent.error)}`);
	}
	const session = await anonymous.POST('/v1/sessions', {
		body: { login_code_id: sent.data.id, code: await loginCode(), unit_system: 'metric' }
	});
	if (typeof session.data?.token !== 'string') {
		throw new Error(`Sign-in failed: ${JSON.stringify(session.error)}`);
	}
	return session.data.token;
}

/** The code from the newest login email, once it has arrived in Mailpit. */
async function loginCode(): Promise<string> {
	const query = new URLSearchParams({ query: `to:"${email}" subject:"login code"` });
	const since = Date.now() - 5000;
	for (let attempt = 0; attempt < 60; attempt++) {
		const response = await fetch(`${mailpitUrl}/api/v1/search?${query.toString()}`);
		const { messages } = (await response.json()) as {
			messages: { Subject: string; Created: string }[];
		};
		// Newest first; older codes are from earlier runs.
		const code = messages
			.filter(({ Created }) => Date.parse(Created) >= since)
			.map(({ Subject }) => /\b\d{6}\b/.exec(Subject)?.[0])
			.find((found) => found !== undefined);
		if (code !== undefined) {
			return code;
		}
		await new Promise((resolve) => setTimeout(resolve, 250));
	}
	throw new Error(`No login email for ${email} in Mailpit (${mailpitUrl})`);
}

const token = await signIn();
const api = createClient<paths>({
	baseUrl: apiUrl,
	headers: { Authorization: `Bearer ${token}` }
});
const existing = await api.GET('/v1/bikes');
if (existing.data?.items.length !== 0) {
	throw new Error(`${email} already has bikes; the demo data needs an empty account`);
}
const { rides } = await seedDemo(api);
process.stdout.write(`Demo garage ready: ${email}, 4 bikes, ${String(rides)} rides\n`);
