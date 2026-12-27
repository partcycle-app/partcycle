import { describe, expect, it } from 'vitest';
import { reportOf } from './client-errors.js';

const origin = 'https://app.example.com';
const context = { page: '/(app)/bikes/[id]', version: 'v1.0.0 (abc1234)', origin };

function thrown(error: Error, stack: string): Error {
	error.stack = stack;
	return error;
}

const chromium = `    at load (${origin}/_app/immutable/chunks/a1.js:1:20)
    at async ${origin}/_app/immutable/entry/app.js:2:30`;

describe('reportOf', () => {
	it('names the error, the calls, the route and the version', () => {
		const message = "Cannot read properties of undefined (reading 'id')";
		const error = thrown(new TypeError(message), `TypeError: ${message}\n${chromium}`);
		expect(reportOf(error, context)).toEqual({
			name: 'TypeError',
			message,
			stack: `at load (${origin}/_app/immutable/chunks/a1.js:1:20)\nat async ${origin}/_app/immutable/entry/app.js:2:30`,
			page: '/(app)/bikes/[id]',
			version: 'v1.0.0 (abc1234)'
		});
	});

	it('reads stacks of WebKit', () => {
		const stack = `load@${origin}/_app/immutable/chunks/a1.js:1:20\n[native code]`;
		expect(reportOf(thrown(new TypeError('oops'), stack), context)?.stack).toBe(
			`load@${origin}/_app/immutable/chunks/a1.js:1:20`
		);
	});

	it.each([
		[
			'Unexpected token \'R\', "Ride "home"" is not valid JSON',
			'Unexpected token \'R\', "…" is not valid JSON'
		],
		[
			'JSON Parse error: Unexpected identifier "Ride"',
			'JSON Parse error: Unexpected identifier "…"'
		]
	])('leaves out the text that is not JSON: %s', (message, expected) => {
		const error = thrown(new SyntaxError(message), `SyntaxError: ${message}\n${chromium}`);
		const report = reportOf(error, context);
		expect(report?.message).toBe(expected);
		expect(report?.stack).not.toContain('Ride');
	});

	it('leaves out queries and email addresses', () => {
		const message = `Cannot open ${origin}/notifications/1/snooze?token=secret for me@example.com`;
		const stack = `Error: ${message}\n    at ${origin}/notifications/1/snooze?token=secret:3:4`;
		const report = reportOf(thrown(new Error(message), stack), context);
		expect(report?.message).toBe(`Cannot open ${origin}/notifications/1/snooze for …`);
		expect(report?.stack).toBe(`at ${origin}/notifications/1/snooze:3:4`);
	});

	it('reports a script file that could not be loaded', () => {
		const error = thrown(new TypeError('Importing a module script failed.'), '');
		expect(reportOf(error, context)?.message).toBe('Importing a module script failed.');
	});

	it.each([
		['no connection', thrown(new TypeError('Failed to fetch'), chromium)],
		['a cancelled request', new DOMException('The user aborted a request.', 'AbortError')],
		['an extension', thrown(new Error('x'), '    at a (chrome-extension://abc/x.js:1:2)')],
		['a script without an address', thrown(new Error('x'), '')],
		['something else than an error', { status: 500 }]
	])('is quiet about %s', (_, error) => {
		expect(reportOf(error, context)).toBeNull();
	});
});
