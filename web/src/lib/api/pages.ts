import { dataOrError } from './ask.js';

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
	for (let count = 0; count < 100; count += 1) {
		const page = dataOrError(await get(cursor));
		items.push(...page.items);
		const next = page.next_cursor;
		if (next === null || next === undefined) {
			return items;
		}
		cursor = next;
	}
	return items;
}
