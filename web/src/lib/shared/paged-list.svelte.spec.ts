import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PagedList, withOlder, type Page } from './paged-list.svelte.js';

interface Entry {
	id: string;
}
type Get = ConstructorParameters<typeof PagedList<Entry>>[0]['get'];
type Answer = Awaited<ReturnType<Get>>;

const entries = (...ids: string[]): Entry[] => ids.map((id) => ({ id }));
const page = (ids: string[], next: string | null = null): Answer => ({
	data: { items: entries(...ids), next_cursor: next },
	response: new Response()
});
const refused: Answer = {
	error: { title: 'Busy', status: 503, detail: 'Busy.' },
	response: new Response(null, { status: 503 })
};

describe('PagedList', () => {
	const get = vi.fn<Get>();
	/** What the page shows: which bike, and its page data. */
	let about = $state('grinder');
	let data = $state.raw<Page<Entry> | null>(null);
	let source = $state.raw({});
	let list: PagedList<Entry>;
	let stop = (): void => undefined;

	/** Opens the page; with `first`, its data has the first page of the list. */
	function open(first: Page<Entry> | null): void {
		about = 'grinder';
		data = first;
		source = {};
		stop = $effect.root(() => {
			list = new PagedList<Entry>({
				about: () => about,
				first: () => data,
				source: () => source,
				get
			});
		});
		flushSync();
	}
	const ids = (): string => list.items.map((entry) => entry.id).join('');

	beforeEach(() => {
		get.mockReset();
	});
	afterEach(() => {
		stop();
	});

	it('shows the first page at once and asks only for more', async () => {
		open({ items: entries('e', 'd'), next: 'after-d' });
		expect(get).not.toHaveBeenCalled();
		expect([ids(), list.more]).toEqual(['ed', true]);

		get.mockResolvedValueOnce(page(['c']));
		list.loadMore();
		expect(list.loading).toBe(true);
		await list.settled();
		expect(get).toHaveBeenCalledExactlyOnceWith({ limit: 50, cursor: 'after-d' });
		expect([ids(), list.more, list.loading]).toEqual(['edc', false, false]);
	});

	it('asks for the first page itself when the page data has none', async () => {
		get.mockResolvedValueOnce(page(['b', 'a']));
		open(null);
		await list.settled();
		expect(get).toHaveBeenCalledExactlyOnceWith({ limit: 50 });
		expect([ids(), list.more]).toEqual(['ba', false]);
	});

	it('keeps what is there when more could not be loaded, and tries again', async () => {
		open({ items: entries('e', 'd'), next: 'after-d' });
		get.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		list.loadMore();
		await list.settled();
		expect(list.failure).toBe('Check your connection and try again.');
		expect(list.loading).toBe(false);
		expect([ids(), list.more]).toEqual(['ed', true]);

		get.mockResolvedValueOnce(page(['c']));
		list.retry();
		expect(list.failure).toBeNull();
		await list.settled();
		expect(ids()).toBe('edc');
	});

	it('shows nothing of the former bike, not even when the new one fails', async () => {
		get.mockResolvedValueOnce(page(['a']));
		open(null);
		await list.settled();

		get.mockResolvedValueOnce(refused);
		about = 'commuter';
		expect(ids()).toBe('');
		await list.settled();
		expect([ids(), list.failure]).toEqual(['', 'Busy.']);
	});

	it('drops an answer about the former bike that comes late', async () => {
		const late = Promise.withResolvers<Answer>();
		open({ items: entries('e', 'd'), next: 'after-d' });
		get.mockReturnValueOnce(late.promise);
		list.loadMore();
		const former = list.settled();

		about = 'commuter';
		data = { items: entries('z'), next: null };
		source = {};
		flushSync();
		expect(list.loading).toBe(false);
		late.resolve(refused);
		await former;
		expect([ids(), list.more, list.failure]).toEqual(['z', false, null]);
	});

	it('only counts the last answer when the choice changes quickly', async () => {
		const slow = Promise.withResolvers<Answer>();
		get.mockReturnValueOnce(slow.promise);
		open(null);
		get.mockResolvedValueOnce(page(['z']));
		about = 'commuter';
		await list.settled();
		slow.resolve(page(['a']));
		await slow.promise;
		await list.settled();
		expect([ids(), list.loading]).toEqual(['z', false]);
	});

	it('loads again what it loaded once something was saved', async () => {
		open({ items: entries('e', 'd'), next: 'after-d' });
		get.mockResolvedValueOnce(page(['c', 'b'], 'after-b'));
		list.loadMore();
		await list.settled();

		// "d" was deleted, "b" too, on another device.
		const again = Promise.withResolvers<Answer>();
		get.mockReturnValueOnce(again.promise);
		data = { items: entries('e', 'c'), next: 'after-c' };
		source = {};
		flushSync();
		// Until the answer is here, the older entries stay.
		expect(ids()).toBe('ecb');
		again.resolve(page(['a']));
		await list.settled();
		expect(get).toHaveBeenLastCalledWith({ limit: 50, cursor: 'after-c' });
		expect([ids(), list.more]).toEqual(['eca', false]);
	});

	it('brings a filtered list up to date, too', async () => {
		get.mockResolvedValueOnce(page(['a']));
		open(null);
		await list.settled();
		get.mockResolvedValueOnce(page(['b']));
		source = {};
		await list.settled();
		expect(ids()).toBe('b');
	});
});

describe('withOlder', () => {
	// "e" is the newest; pages of two entries.
	const ids = (first: string, loaded: string): string => {
		const list = (text: string): { id: string }[] => Array.from(text, (id) => ({ id }));
		return withOlder(list(first), list(loaded))
			.map((entry) => entry.id)
			.join('');
	};

	it('adds the older entries that were loaded before', () => {
		expect(ids('ed', '')).toBe('ed');
		expect(ids('ed', 'edcb')).toBe('edcb');
	});

	it('lists an entry once after a newer one was deleted', () => {
		expect(ids('ec', 'edcb')).toBe('ecb');
	});

	it('leaves no gap after a new entry came in', () => {
		expect(ids('ed', 'dcba')).toBe('edcba');
		expect(ids('fe', 'edcb')).toBe('fedcb');
	});

	it('keeps what was loaded when only new entries are on the first page', () => {
		expect(ids('hg', 'edcb')).toBe('hgedcb');
	});

	it('is empty when nothing is left', () => {
		expect(ids('', 'ed')).toBe('');
	});
});
