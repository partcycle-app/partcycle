import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';

type Report = components['schemas']['ClientError'];

/** For one page load: an error in a loop must not send forever. */
const MAX_REPORTS = 10;

/** How browsers say that there was no answer, e.g. offline. Not our error. */
const noAnswer =
	/^(?:Failed to fetch|Load failed|NetworkError when attempting to fetch resource\.)$/;
/** A call in a stack trace: ends with line and column, in brackets in Chromium. */
const call = /:\d+:\d+\)?$/;

/**
 * What to report about something that was thrown, or `null` if it is not an
 * error of the app: no connection, a cancelled request, or a script that the
 * browser or an extension put into the page.
 *
 * Personal data stays in the browser. Messages come from the browser or from
 * our code, but can quote what it was working on.
 */
export function reportOf(
	error: unknown,
	context: { page: string | null; version: string; origin: string }
): Report | null {
	if (!(error instanceof Error) || error.name === 'AbortError' || noAnswer.test(error.message)) {
		return null;
	}
	// Without the message, which Chromium repeats in front.
	const calls = (error.stack ?? '').split('\n').filter((line) => call.test(line.trim()));
	const ours = calls.some((line) => line.includes(`${context.origin}/`));
	// WebKit has no stack for a script file that could not be loaded.
	if (!ours && !/module/i.test(error.message)) {
		return null;
	}
	return {
		name: error.name,
		message: withoutData(error),
		stack: calls.map((line) => withoutQuery(line.trim())).join('\n'),
		page: context.page,
		version: context.version
	};
}

function withoutData({ name, message }: Error): string {
	// Says which text is not valid JSON: "Unexpected token 'x', "<text>" is not …".
	const text = name === 'SyntaxError' ? message.replace(/".*"/s, '"…"') : message;
	return withoutQuery(text).replace(/[^\s"'<>]+@[^\s"'<>]+/g, '…');
}

/** Addresses can hold tokens behind the `?`. */
function withoutQuery(text: string): string {
	return text.replace(
		/(https?:\/\/[^\s?#"')]*)[?#][^\s"')]*?(?=(?::\d+:\d+)?(?:[\s"')]|$))/g,
		'$1'
	);
}

const sent = new Set<string>();

/** Reports an error to the API, each once. Never fails itself. */
export async function reportError(
	error: unknown,
	page: string | null,
	version: string
): Promise<void> {
	const report = reportOf(error, { page, version, origin: location.origin });
	if (report === null) {
		return;
	}
	const key = `${report.message}\n${report.stack ?? ''}`;
	if (sent.has(key) || sent.size >= MAX_REPORTS) {
		return;
	}
	sent.add(key);
	try {
		// Also arrives when the page is left right away.
		await api.POST('/v1/client-errors', { body: report, keepalive: true });
	} catch {
		// No connection. The error is still in the browser's console.
	}
}
