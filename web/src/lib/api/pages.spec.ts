import { expect, it, vi } from 'vitest';
import { allPages } from './pages.js';

const page = (items: string[], next_cursor: string | null) => ({
	data: { items, next_cursor },
	response: new Response()
});

it('follows the cursor to the last page', async () => {
	const get = vi
		.fn<(cursor: string | undefined) => Promise<ReturnType<typeof page>>>()
		.mockResolvedValueOnce(page(['a', 'b'], 'after-b'))
		.mockResolvedValueOnce(page(['c'], null));
	expect(await allPages(get)).toEqual(['a', 'b', 'c']);
	expect(get.mock.calls).toEqual([[undefined], ['after-b']]);
});

it('fails as a whole when one page fails, rather than leaving something out', async () => {
	const get = vi
		.fn()
		.mockResolvedValueOnce(page(['a'], 'after-a'))
		.mockResolvedValueOnce({ response: new Response(null, { status: 503 }) });
	await expect(allPages(get)).rejects.toMatchObject({ status: 503 });
});

it('stops when a server never stops handing out cursors', async () => {
	const get = vi.fn(() => Promise.resolve(page(['a'], 'again')));
	expect(await allPages(get)).toHaveLength(100);
});
