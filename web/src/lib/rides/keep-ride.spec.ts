import { beforeEach, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { hiddenConflicts } from '#lib/shared/hidden.svelte.js';
import { settleToasts, toasts } from '#lib/shared/toast.svelte.js';
import { keep } from './keep-ride.js';

vi.mock('$app/navigation', () => ({ refreshAll: () => Promise.resolve() }));

const answer = (status: number): never => ({ response: new Response(null, { status }) }) as never;
const conflict = { id: 'a' } as Parameters<typeof keep>[0];
const accept = vi.spyOn(api, 'POST');
const dismiss = vi.spyOn(api, 'DELETE');

beforeEach(() => {
	accept.mockReset().mockResolvedValue(answer(204));
	dismiss.mockReset().mockResolvedValue(answer(204));
	hiddenConflicts.ids = [];
	toasts.current = null;
});

it('keeps the new ride or the one that was there', async () => {
	keep(conflict, true, 'Long version');
	await settleToasts();
	expect([accept.mock.calls.length, dismiss.mock.calls.length]).toEqual([1, 0]);
	keep(conflict, false, 'Morning loop');
	await settleToasts();
	expect([accept.mock.calls.length, dismiss.mock.calls.length]).toEqual([1, 1]);
});

it('asks again which one to keep when the choice was not saved', async () => {
	accept.mockResolvedValueOnce(answer(503));
	keep(conflict, true, 'Long version');
	expect(hiddenConflicts.ids).toEqual(['a']);
	await settleToasts();
	expect(hiddenConflicts.ids).toEqual([]);
	expect(toasts.current?.message).toContain('could not be saved');
});
