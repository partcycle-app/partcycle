import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { settleToasts, toasts } from '#lib/shared/toast.svelte.js';
import {
	connectionOf,
	disconnect,
	link,
	settleDisconnect,
	syncNow,
	watchSync
} from './sync.svelte.js';

const refreshAll = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock('$app/navigation', () => ({ refreshAll, goto: vi.fn() }));

type Connection = components['schemas']['Connection'];

const before = '2026-12-24T11:00:00Z';
const connection = (change: Partial<Connection> = {}): Connection => ({
	...empty.connection,
	provider: 'intervals',
	account_id: 'i1',
	method: 'oauth',
	connected_at: '2026-12-01T00:00:00Z',
	status: 'active',
	synced_at: before,
	withheld_rides: 0,
	gear: [],
	...change
});
const answer = (status: number, data?: unknown): never =>
	({ response: new Response(null, { status }), ...(data === undefined ? {} : { data }) }) as never;

const get = vi.spyOn(api, 'GET');
const post = vi.spyOn(api, 'POST');
const remove = vi.spyOn(api, 'DELETE');

beforeEach(() => {
	vi.useFakeTimers();
	for (const mock of [get, post, remove]) {
		mock.mockReset();
	}
	refreshAll.mockClear();
	toasts.current = null;
});
afterEach(() => {
	vi.useRealTimers();
});

describe('watchSync', () => {
	it('asks until the rides are here, also past a lost connection and an error', async () => {
		get
			.mockResolvedValueOnce(answer(200, connection()))
			.mockRejectedValueOnce(new TypeError('Failed to fetch'))
			.mockResolvedValueOnce(answer(503))
			.mockResolvedValueOnce(answer(200, connection({ synced_at: '2026-12-24T12:00:00Z' })));
		const watching = watchSync(before);
		// Another screen asks for the same: one is enough.
		await watchSync(before);
		await vi.advanceTimersByTimeAsync(4 * 1500);
		await watching;
		expect(get).toHaveBeenCalledTimes(4);
		expect(refreshAll).toHaveBeenCalledOnce();
		expect(toasts.current?.message).toBe('Your rides are up to date');
		expect(link.syncing).toBe(false);
	});

	it.each([401, 404])('stops quietly once the account is gone (%i)', async (status) => {
		get.mockResolvedValueOnce(answer(status));
		const watching = watchSync(before);
		await vi.advanceTimersByTimeAsync(1500);
		await watching;
		expect([toasts.current, link.syncing]).toEqual([null, false]);
	});

	it('says when Intervals.icu ended the access', async () => {
		get.mockResolvedValueOnce(answer(200, { ...connection(), sync_error: 'revoked' }));
		const watching = watchSync(before);
		await vi.advanceTimersByTimeAsync(1500);
		await watching;
		expect(toasts.current).toMatchObject({
			message: 'Intervals.icu ended our access',
			action: { label: 'Connect again' }
		});
	});

	it('gives up after two minutes', async () => {
		get.mockResolvedValue(answer(200, connection()));
		const watching = watchSync(before);
		await vi.advanceTimersByTimeAsync(125_000);
		await watching;
		expect(toasts.current?.message).toContain('takes longer than usual');
		expect(link.syncing).toBe(false);
	});
});

it('can be asked to sync again after that failed', async () => {
	post.mockRejectedValueOnce(new TypeError('Failed to fetch'));
	await syncNow(connection());
	expect(toasts.current?.message).toBe('Could not sync. Check your connection and try again.');
	expect([link.syncing, get.mock.calls.length]).toEqual([false, 0]);
});

describe('disconnect', () => {
	it('hides the account at once, and shows it again when that failed', async () => {
		remove.mockResolvedValueOnce(answer(503));
		disconnect();
		expect(connectionOf({ connection: connection() } as never)).toBeNull();
		expect(remove).not.toHaveBeenCalled();
		await settleToasts();
		expect(connectionOf({ connection: connection() } as never)).not.toBeNull();
		expect(toasts.current?.message).toContain('still connected');
	});

	it('is through before the account is connected again', async () => {
		const removed = Promise.withResolvers<never>();
		remove.mockReturnValueOnce(removed.promise);
		disconnect();
		let through = false;
		const settled = settleDisconnect().then(() => (through = true));
		await vi.advanceTimersByTimeAsync(0);
		expect([remove.mock.calls.length, through]).toEqual([1, false]);
		removed.resolve(answer(204));
		await settled;
		expect(link.disconnecting).toBe(false);
	});
});
