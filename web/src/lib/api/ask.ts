import { error } from '@sveltejs/kit';
import { offline, problemOf } from './client.js';
import type { Problem } from './problem.js';

/** What openapi-fetch resolves to. */
export interface Result {
	data?: unknown;
	error?: unknown;
	response: Response;
}

/** What an answer brings along; nothing for a 204. */
type DataOf<R extends Result> = Exclude<R['data'], undefined>;

export interface Refused {
	ok: false;
	problem: Problem;
	/** Why, in a sentence to show. */
	message: string;
}

export type Answer<R extends Result> = { ok: true; data: DataOf<R> } | Refused;

/** Sentences by the API's error code, where a screen knows more than the code says. */
type Sentences = Readonly<Record<string, string>>;

function refused(problem: Problem, sentences: Sentences): Refused {
	const own = problem.code === undefined ? undefined : sentences[problem.code];
	return { ok: false, problem, message: own ?? problem.detail ?? problem.title };
}

/**
 * Sends a request of the API client and never throws: the data, or why there
 * is none. No connection is a reason like any other, with status 0.
 */
export async function ask<R extends Result>(
	request: Promise<R>,
	sentences: Sentences = {}
): Promise<Answer<R>> {
	let result: R;
	try {
		result = await request;
	} catch {
		return refused(offline, sentences);
	}
	return result.response.ok
		? { ok: true, data: result.data as DataOf<R> }
		: refused(problemOf(result), sentences);
}

/** The same for removing something: gone already (404) is just as good. */
export async function askToRemove(request: Promise<Result>): Promise<Refused | { ok: true }> {
	const answer = await ask(request);
	return answer.ok || answer.problem.status === 404 ? { ok: true } : answer;
}

/** For the `load` of a page: the data of an answer, or the error page. */
export function dataOrError<R extends Result>(result: R): DataOf<R> {
	if (result.data === undefined) {
		const problem = problemOf(result);
		error(result.response.ok ? 500 : result.response.status, problem.detail ?? problem.title);
	}
	return result.data as DataOf<R>;
}
