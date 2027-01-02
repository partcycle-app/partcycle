/**
 * Answers of the API that the page asked for before the app started
 * (scripts/preload.ts). Each is for the first who asks.
 */

declare global {
	interface Window {
		/** By address; `undefined` if the request failed. Not there while developing. */
		early?: Map<string, Promise<Response | undefined>>;
	}
}

type Early = Window['early'];

/** The early answer to a request, if there is one. Without it, or if it failed, ask as usual. */
export async function takeEarly(
	{ method, url }: Pick<Request, 'method' | 'url'>,
	early: Early = window.early
): Promise<Response | undefined> {
	if (method !== 'GET') {
		// It may change what the others say.
		early?.clear();
		return undefined;
	}
	const answer = early?.get(url);
	early?.delete(url);
	return await answer;
}

/** The first page is there: whoever asks from now on wants to know how it is now. */
export function dropEarly(early: Early = window.early): void {
	early?.clear();
}
