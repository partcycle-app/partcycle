import { expect } from '@playwright/test';
import { mailpitUrl } from './env.ts';

/** An email as Mailpit stores it. */
export interface Email {
	id: string;
	subject: string;
	text: string;
}

interface Summary {
	ID: string;
	Subject: string;
}

/**
 * Waits for the newest email to `to` whose subject matches, and returns it.
 * Every test signs in with its own address, so tests never see each
 * other's mail.
 */
export async function waitForEmail(to: string, subject: RegExp, timeout = 15_000): Promise<Email> {
	let found: Summary | undefined;
	await expect
		.poll(
			async () => {
				const query = new URLSearchParams({ query: `to:"${to}"` });
				const response = await fetch(`${mailpitUrl}/api/v1/search?${query.toString()}`);
				const body = (await response.json()) as { messages: Summary[] };
				// Newest first.
				found = body.messages.find((m) => subject.test(m.Subject));
				return found !== undefined;
			},
			{ message: `email to ${to} matching ${subject.source}`, timeout }
		)
		.toBe(true);
	if (found === undefined) {
		throw new Error('unreachable: poll passed without an email');
	}
	const response = await fetch(`${mailpitUrl}/api/v1/message/${found.ID}`);
	const message = (await response.json()) as { Text: string };
	return { id: found.ID, subject: found.Subject, text: message.Text };
}

/** The 6-digit code from the newest login email to `to`. */
export async function loginCode(to: string): Promise<string> {
	const email = await waitForEmail(to, /login code/);
	const code = /\b(\d{6})\b/.exec(email.subject)?.[1];
	if (code === undefined) {
		throw new Error(`no code in subject ${JSON.stringify(email.subject)}`);
	}
	return code;
}
