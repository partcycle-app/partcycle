import { beforeEach, describe, expect, it, vi } from 'vitest';
import { toasts } from './toast.svelte.js';
import { removeAll, undoAction, type Undo } from './undo.js';

const refreshAll = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock('$app/navigation', () => ({ refreshAll }));

const answer = (status: number) => ({ response: new Response(null, { status }) });
const undo = vi.fn<Undo>();

describe('undoAction', () => {
	beforeEach(() => {
		toasts.current = null;
		refreshAll.mockClear();
		undo.mockReset();
	});

	it.each([204, 404])('is quiet when the change is gone (%i)', async (status) => {
		undo.mockResolvedValueOnce(answer(status));
		await undoAction(undo).run();
		expect(toasts.current).toBeNull();
		expect(refreshAll).toHaveBeenCalledOnce();
	});

	it('says so without a connection, and tries again', async () => {
		undo.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		await undoAction(undo).run();
		expect(toasts.current).toMatchObject({
			message: 'Could not undo. Check your connection and try again.',
			action: { label: 'Try again' }
		});
		// Loading the page again would only lead to an error page.
		expect(refreshAll).not.toHaveBeenCalled();

		undo.mockResolvedValueOnce(answer(204));
		await toasts.current?.action?.run();
		expect(undo).toHaveBeenCalledTimes(2);
		expect(refreshAll).toHaveBeenCalledOnce();
	});

	it.each([
		[503, true],
		[429, true],
		[409, false]
	])('offers another try only if it can help (%i: %s)', async (status, again) => {
		undo.mockResolvedValueOnce(answer(status));
		await undoAction(undo).run();
		expect(toasts.current?.message).toMatch(/^Could not undo\. /);
		expect(toasts.current?.action !== undefined).toBe(again);
		expect(refreshAll).toHaveBeenCalledOnce();
	});
});

describe('removeAll', () => {
	const statusOf = async (...statuses: number[]): Promise<number> =>
		(await removeAll(statuses.map((status) => Promise.resolve(answer(status))))).response.status;

	it('reports the one that failed, not one that was gone already', async () => {
		expect(await statusOf(204, 404, 503)).toBe(503);
		expect(await statusOf(204, 404)).toBe(204);
	});
});
