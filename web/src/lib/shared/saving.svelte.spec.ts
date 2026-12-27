import { expect, it, vi } from 'vitest';
import { Saving } from './saving.svelte.js';

it('is busy while it saves, and does nothing else meanwhile', async () => {
	const saving = new Saving();
	const { promise, resolve } = Promise.withResolvers<null>();
	const first = saving.run(() => promise);
	expect(saving.busy).toBe(true);
	const second = vi.fn(() => Promise.resolve(null));
	expect(await saving.run(second)).toBe(false);
	expect(second).not.toHaveBeenCalled();
	resolve(null);
	expect(await first).toBe(true);
	expect(saving.busy).toBe(false);
});

it('says why it failed until the next try', async () => {
	const saving = new Saving();
	expect(await saving.submit(() => Promise.resolve('No.'))).toBe(false);
	expect(saving).toMatchObject({ busy: false, failure: 'No.' });
	expect(await saving.submit(() => Promise.resolve(null))).toBe(true);
	expect(saving.failure).toBeNull();
});

it('stays busy after a form was saved, but not after an error', async () => {
	const saving = new Saving();
	await expect(saving.submit(() => Promise.reject(new Error('Bug')))).rejects.toThrow('Bug');
	expect(saving.busy).toBe(false);
	await saving.submit(() => Promise.resolve(null));
	expect(saving.busy).toBe(true);
});
