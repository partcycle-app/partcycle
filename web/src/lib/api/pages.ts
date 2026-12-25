import { error } from '@sveltejs/kit';
import { problemOf } from './client.js';

interface PageResult<T> {
	data?: { items: T[]; next_cursor?: string | null };
	error?: unknown;
	response: Response;
}

/**
 * Follows `next_cursor` until the last page. `get` fetches one page for a
 * cursor (`undefined` for the first).
 */
export async function allPages<T>(
	get: (cursor: string | undefined) => Promise<PageResult<T>>
): Promise<T[]> {
	const items: T[] = [];
	let cursor: string | undefined;
	// A hard stop in case a server keeps handing out cursors.
	for (let page = 0; page < 100; page += 1) {
		const result = await get(cursor);
		if (result.data === undefined) {
			const problem = problemOf(result);
			error(result.response.status, problem.detail ?? problem.title);
		}
		items.push(...result.data.items);
		const next = result.data.next_cursor;
		if (next === null || next === undefined) {
			return items;
		}
		cursor = next;
	}
	return items;
}
