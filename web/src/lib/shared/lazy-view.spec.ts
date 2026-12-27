import { describe, expect, it, vi } from 'vitest';
import { LazyView } from './lazy-view.svelte.js';

describe('LazyView', () => {
	it('loads nothing on other screens', async () => {
		const load = vi.fn(() => Promise.resolve({ default: 'table' }));
		const view = new LazyView({ current: false }, load);
		await view.ready();
		expect(load).not.toHaveBeenCalled();
		expect(view.current).toBeNull();
	});

	it('is there once it is ready, and loads only once', async () => {
		const screen = { current: true };
		const load = vi.fn(() => Promise.resolve({ default: 'table' }));
		const view = new LazyView(screen, load);
		expect(view.current).toBeNull();
		await view.ready();
		await view.ready();
		expect(load).toHaveBeenCalledTimes(1);
		expect(view.current).toBe('table');
		screen.current = false;
		expect(view.current).toBeNull();
	});

	it('tries again after a failure', async () => {
		const load = vi
			.fn(() => Promise.resolve({ default: 'table' }))
			.mockRejectedValueOnce(new Error('offline'));
		const view = new LazyView({ current: true }, load);
		await expect(view.ready()).rejects.toThrow('offline');
		await view.ready();
		expect(view.current).toBe('table');
	});
});
