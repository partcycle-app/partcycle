import { beforeEach, describe, expect, it, vi } from 'vitest';
import { hiddenRides, hide, settle } from './hidden.svelte.js';
import { toasts } from './toast.svelte.js';

const refreshAll = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock('$app/navigation', () => ({ refreshAll }));

const answer = (status: number) => () =>
	Promise.resolve({ response: new Response(null, { status }) });

describe('settle', () => {
	beforeEach(() => {
		toasts.current = null;
		hiddenRides.ids = [];
		refreshAll.mockClear();
		hide(hiddenRides, 'a');
	});

	it.each([204, 404])('is quiet when the ride is gone (%i)', async (status) => {
		await settle(hiddenRides, 'a', answer(status), 'Not deleted');
		expect(toasts.current).toBeNull();
		// Pages of a list that are already here still have it.
		expect(hiddenRides.ids).toEqual(['a']);
		expect(refreshAll).toHaveBeenCalledOnce();
	});

	it.each([
		['the server refuses', answer(500)],
		['there is no connection', () => Promise.reject(new TypeError('Failed to fetch'))]
	])('shows the ride again and says so when %s', async (_, request) => {
		await settle(hiddenRides, 'a', request, 'Not deleted');
		expect(toasts.current?.message).toBe('Not deleted');
		expect(hiddenRides.ids).toEqual([]);
	});
});
