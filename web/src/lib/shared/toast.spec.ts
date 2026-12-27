import { afterEach, describe, expect, it, vi } from 'vitest';
import { cancelToast, dismissToast, settleToasts, showToast, toasts } from './toast.svelte.js';

afterEach(() => {
	vi.useRealTimers();
	toasts.current = null;
});

describe('toast with a pending step', () => {
	it('runs the step when the toast times out', () => {
		vi.useFakeTimers();
		const commit = vi.fn();
		showToast('Deleted ride', { label: 'Undo', run: vi.fn() }, commit);
		expect(commit).not.toHaveBeenCalled();
		vi.advanceTimersByTime(6000);
		expect(commit).toHaveBeenCalledOnce();
		expect(toasts.current).toBeNull();
	});

	it('runs the step when the next toast replaces it', () => {
		const commit = vi.fn();
		showToast('Deleted ride', undefined, commit);
		showToast('Something else');
		expect(commit).toHaveBeenCalledOnce();
	});

	it('drops the step on Undo, and never runs it twice', () => {
		const commit = vi.fn();
		showToast('Deleted ride', undefined, commit);
		const id = toasts.current?.id ?? 0;
		cancelToast(id);
		dismissToast(id);
		showToast('Next');
		expect(commit).not.toHaveBeenCalled();
	});

	it('waits for the step, also for one that is already on its way', async () => {
		const through: string[] = [];
		const slow = (name: string) => async (): Promise<void> => {
			await Promise.resolve();
			through.push(name);
		};
		showToast('Deleted ride', undefined, slow('first'));
		showToast('Deleted ride', undefined, slow('second'));
		await settleToasts();
		expect(through).toEqual(['first', 'second']);
		expect(toasts.current).toBeNull();
	});
});
