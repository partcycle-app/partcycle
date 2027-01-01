import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import { upload } from './import.js';
import { readExport } from './read-export.js';
import { StravaExport } from './strava-export.svelte.js';

vi.mock('$app/navigation', () => ({ refreshAll: () => Promise.resolve() }));
vi.mock(import('./import.js'), async (original) => ({ ...(await original()), upload: vi.fn() }));
vi.mock(import('./read-export.js'), () => ({ readExport: vi.fn() }));

type StravaImport = components['schemas']['StravaImport'];

const read = vi.mocked(readExport);
const send = vi.mocked(upload);
const get = vi.spyOn(api, 'GET');
const post = vi.spyOn(api, 'POST');
const remove = vi.spyOn(api, 'DELETE');

const answer = (status: number, data?: unknown): never =>
	({ response: new Response(null, { status }), ...(data === undefined ? {} : { data }) }) as never;
const found = (status: StravaImport['status']): StravaImport =>
	({
		id: 'i1',
		status,
		summary: status === 'ready' ? { bikes: [], rides: 4 } : null
	}) as unknown as StravaImport;
const zip = new File(['zip'], 'export.zip');

beforeEach(() => {
	vi.useFakeTimers();
	for (const mock of [read, send, get, post, remove]) {
		mock.mockReset();
	}
});
afterEach(() => {
	vi.useRealTimers();
});

describe('adding an export', () => {
	it('sends what the browser has read, not the ZIP', async () => {
		read.mockResolvedValueOnce({ json: '{}' });
		send.mockResolvedValueOnce({ data: found('ready') });
		const strava = new StravaExport(() => [], null);
		await strava.add(zip);
		expect(send.mock.calls.map(([path]) => path)).toEqual(['/v1/strava-imports/parsed']);
		expect([strava.id, strava.busy, strava.free]).toEqual(['i1', false, false]);
	});

	it('has the server read it when this browser cannot', async () => {
		read.mockResolvedValueOnce(null);
		send.mockResolvedValueOnce({ data: found('processing') });
		const strava = new StravaExport(() => [], null);
		await strava.add(zip);
		expect(send.mock.calls.map(([path]) => path)).toEqual(['/v1/strava-imports']);
		expect(strava.busy).toBe(true);
	});

	it('can be tried again after the connection was lost', async () => {
		read.mockResolvedValue({ json: '{}' });
		const problem = { type: 'about:blank', title: 'No connection', status: 0, detail: 'Offline.' };
		send.mockResolvedValueOnce({ problem });
		const strava = new StravaExport(() => [], null);
		await strava.add(zip);
		expect([strava.error, strava.free]).toEqual(['Offline.', true]);

		send.mockResolvedValueOnce({ data: found('ready') });
		await strava.add(zip);
		expect([strava.error, strava.id]).toEqual([null, 'i1']);
	});

	it('takes one at a time', async () => {
		const reading = Promise.withResolvers<null>();
		read.mockReturnValueOnce(reading.promise);
		const strava = new StravaExport(() => [], 1);
		const first = strava.add(zip);
		await strava.add(zip);
		expect(strava.error).toContain('still being uploaded or read');
		expect(read).toHaveBeenCalledOnce();
		reading.resolve(null);
		await first;
		// Three bytes are over the limit of one: not even sent.
		expect(strava.error).toContain('The ZIP is over');
		expect(send).not.toHaveBeenCalled();
	});
});

describe('waiting for the server', () => {
	/** An import from before, after the first answer. */
	async function resumed(first: () => Promise<never>): Promise<StravaExport> {
		get.mockImplementationOnce(first);
		const strava = new StravaExport(() => [], null);
		strava.resume('i1');
		await vi.advanceTimersByTimeAsync(0);
		return strava;
	}

	it('asks again until it is read, slower after an error', async () => {
		const strava = await resumed(() => Promise.resolve(answer(200, found('processing'))));
		get.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		strava.poll();
		await vi.advanceTimersByTimeAsync(1500);
		expect([get.mock.calls.length, strava.stalled]).toEqual([2, true]);

		get.mockResolvedValueOnce(answer(200, found('ready')));
		strava.poll();
		await vi.advanceTimersByTimeAsync(4900);
		expect(get).toHaveBeenCalledTimes(2);
		await vi.advanceTimersByTimeAsync(100);
		expect([strava.stalled, strava.busy, strava.current?.status]).toEqual([false, false, 'ready']);
		expect(strava.poll()).toBeUndefined();
	});

	it('forgets an import that is gone', async () => {
		const strava = await resumed(() => Promise.resolve(answer(404)));
		expect([strava.free, strava.stalled]).toEqual([true, false]);
	});

	it('ignores an answer about an import that was discarded meanwhile', async () => {
		const strava = await resumed(() => Promise.resolve(answer(200, found('processing'))));
		const late = Promise.withResolvers<never>();
		get.mockReturnValueOnce(late.promise);
		strava.poll();
		await vi.advanceTimersByTimeAsync(1500);
		remove.mockResolvedValueOnce(answer(204));
		await strava.discard();
		late.resolve(answer(200, found('ready')));
		await vi.advanceTimersByTimeAsync(0);
		expect([strava.id, strava.current]).toEqual([null, null]);
	});
});

describe('a matched import', () => {
	async function ready(): Promise<StravaExport> {
		read.mockResolvedValueOnce({ json: '{}' });
		send.mockResolvedValueOnce({ data: found('ready') });
		const strava = new StravaExport(() => [], null);
		await strava.add(zip);
		return strava;
	}

	it('stays when it could not be applied', async () => {
		const strava = await ready();
		post.mockRejectedValueOnce(new TypeError('Failed to fetch'));
		expect(await strava.apply()).toBe(false);
		expect([strava.id, strava.applying, strava.applied]).toEqual(['i1', false, null]);
		expect(strava.error).toBe('Check your connection and try again.');

		post.mockResolvedValueOnce(answer(200, { created: 4 }));
		expect(await strava.apply()).toBe(true);
		expect([strava.error, strava.free, strava.applied?.created]).toEqual([null, true, 4]);
	});

	it('stays when it could not be discarded, and goes if it was gone already', async () => {
		const strava = await ready();
		remove.mockResolvedValueOnce(answer(503));
		await strava.discard();
		expect(strava.id).toBe('i1');
		expect(strava.error).not.toBeNull();
		remove.mockResolvedValueOnce(answer(404));
		await strava.discard();
		expect([strava.id, strava.error]).toEqual([null, null]);
	});
});
