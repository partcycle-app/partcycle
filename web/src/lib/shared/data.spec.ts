import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { hiddenRules } from './hidden.svelte.js';
import { forgetLists, forgetOnWrite, loadComponentTypes, loadRules } from './data.js';

const answer = (ids: string[]): never =>
	({
		data: { items: ids.map((id) => ({ id })), next_cursor: null },
		response: new Response()
	}) as never;

describe('shared lists', () => {
	const get = vi.spyOn(api, 'GET');

	beforeEach(() => {
		vi.useFakeTimers();
		// Past what other tests loaded.
		vi.setSystemTime(Date.now() + 2 * 3_600_000);
		forgetLists();
		get.mockImplementation(() => Promise.resolve(answer(['a'])));
	});
	afterEach(() => {
		get.mockReset();
		vi.useRealTimers();
	});

	it('asks once for all who need a list at the same time', async () => {
		const [first, second] = await Promise.all([loadRules(fetch), loadRules(fetch)]);
		expect(second).toEqual(first);
		expect(get).toHaveBeenCalledOnce();
	});

	it('leaves out a rule that is being removed, until it is undone', async () => {
		get.mockImplementation(() => Promise.resolve(answer(['a', 'b'])));
		hiddenRules.ids = ['a'];
		expect(await loadRules(fetch)).toEqual([{ id: 'b' }]);
		hiddenRules.ids = [];
		expect(await loadRules(fetch)).toHaveLength(2);
		expect(get).toHaveBeenCalledOnce();
	});

	it('asks again after a while, for the catalog much later', async () => {
		await Promise.all([loadRules(fetch), loadComponentTypes(fetch)]);
		vi.advanceTimersByTime(31_000);
		await loadComponentTypes(fetch);
		expect(get).toHaveBeenCalledTimes(2);
		await loadRules(fetch);
		expect(get).toHaveBeenCalledTimes(3);
	});

	it('does not keep a failure', async () => {
		get.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		await expect(loadRules(fetch)).rejects.toThrow('Failed to fetch');
		expect(await loadRules(fetch)).toHaveLength(1);
	});

	it('forgets a list asked for before something was saved, also if the answer comes later', async () => {
		const { promise: late, resolve } = Promise.withResolvers<never>();
		get.mockReturnValueOnce(late);
		const before = loadRules(fetch);
		forgetLists();
		get.mockReturnValueOnce(Promise.resolve(answer(['a', 'b'])));
		expect(await loadRules(fetch)).toHaveLength(2);
		resolve(answer(['a']));
		await before;
		expect(await loadRules(fetch)).toHaveLength(2);
	});

	it('forgets with every request that changes something', async () => {
		forgetOnWrite();
		const respond = (): Promise<Response> => Promise.resolve(new Response(null, { status: 204 }));
		await loadRules(fetch);
		await api.DELETE('/v1/sessions/current', { baseUrl: 'http://api.test', fetch: respond });
		await loadRules(fetch);
		expect(get).toHaveBeenCalledTimes(2);
	});
});
