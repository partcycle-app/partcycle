import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { hiddenEntries, hiddenRules } from '#lib/shared/hidden.svelte.js';
import { cancelToast, settleToasts, toasts } from '#lib/shared/toast.svelte.js';
import { removeEntry } from './remove-entry.js';
import { removeRule } from './remove-rule.js';

const refreshAll = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock('$app/navigation', () => ({ refreshAll }));

const answer = (status: number): never => ({ response: new Response(null, { status }) }) as never;
const remove = vi.spyOn(api, 'DELETE');

/** Presses "Undo" as the toaster does: the toast closes first. */
async function pressUndo(): Promise<void> {
	const toast = toasts.current;
	cancelToast(toast?.id ?? 0);
	await toast?.action?.run();
}

beforeEach(() => {
	remove.mockReset().mockResolvedValue(answer(204));
	refreshAll.mockClear();
});
afterEach(async () => {
	await settleToasts();
	hiddenEntries.ids = [];
	hiddenRules.ids = [];
});

describe('removeEntry', () => {
	it.each([
		['service', '/v1/services/{id}'],
		['measurement', '/v1/measurements/{id}']
	] as const)('deletes a %s only once the toast is gone', async (kind, path) => {
		removeEntry(kind, 'a');
		expect(hiddenEntries.ids).toEqual(['a']);
		expect(remove).not.toHaveBeenCalled();
		await settleToasts();
		// `keepalive`, or leaving the page would cancel it.
		expect(remove).toHaveBeenCalledExactlyOnceWith(path, {
			params: { path: { id: 'a' } },
			keepalive: true
		});
	});

	it('deletes nothing after Undo', async () => {
		removeEntry('service', 'a');
		await pressUndo();
		await settleToasts();
		expect(hiddenEntries.ids).toEqual([]);
		expect(remove).not.toHaveBeenCalled();
	});

	it('takes both when a second one follows quickly', async () => {
		removeEntry('service', 'a');
		removeEntry('service', 'b');
		await settleToasts();
		expect(remove).toHaveBeenCalledTimes(2);
	});
});

describe('removeRule', () => {
	it('leaves the reminder out of the lists, and back in after Undo', async () => {
		await removeRule({ id: 'a', kind: 'wax' });
		expect(hiddenRules.ids).toEqual(['a']);
		expect(refreshAll).toHaveBeenCalledOnce();
		await pressUndo();
		expect(hiddenRules.ids).toEqual([]);
		expect(refreshAll).toHaveBeenCalledTimes(2);
		expect(remove).not.toHaveBeenCalled();
	});

	it('brings the reminder back when it could not be removed', async () => {
		remove.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		await removeRule({ id: 'a', kind: 'wax' });
		const shown = toasts.current?.id ?? 0;
		await settleToasts();
		expect(toasts.current?.id).not.toBe(shown);
		expect(toasts.current?.message).toContain('could not be removed');
		expect(hiddenRules.ids).toEqual([]);
	});
});
