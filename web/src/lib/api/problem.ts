import { problemText } from './problem-texts.js';

/** An RFC 9457 problem details body, as every API error returns it. */
export interface Problem {
	type: string;
	title: string;
	status: number;
	/** What went wrong, in a sentence to show. */
	detail?: string;
	instance?: string;
	/** Machine-readable error code, e.g. `invalid_code`. */
	code?: string;
	/** Extension members, e.g. the fields of a validation error. */
	[extension: string]: unknown;
}

/**
 * Reads a problem details body. Anything else (a proxy's HTML error page,
 * a network failure) becomes a generic problem with the given status.
 * Always with a `detail`: the API sends a code instead of a sentence.
 */
export function toProblem(body: unknown, status: number): Problem {
	if (isProblem(body)) {
		// RFC 9457: a missing type means "about:blank".
		const code = typeof body.code === 'string' ? body.code : undefined;
		return {
			...body,
			type: typeof body.type === 'string' ? body.type : 'about:blank',
			detail: typeof body.detail === 'string' ? body.detail : problemText(body.status, code)
		};
	}
	return {
		type: 'about:blank',
		title: 'Unexpected response',
		status,
		detail: problemText(status)
	};
}

function isProblem(
	body: unknown
): body is Record<string, unknown> & Pick<Problem, 'title' | 'status'> {
	if (typeof body !== 'object' || body === null) {
		return false;
	}
	const { title, status } = body as Record<string, unknown>;
	return typeof title === 'string' && typeof status === 'number';
}
