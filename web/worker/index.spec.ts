import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import worker, { type Env } from './index.js';

const send = vi.fn<Env['EMAIL']['send']>();
const fetchApi = vi.fn<typeof fetch>();
const env: Env = {
	API_URL: 'https://api.example.com',
	ALERT_EMAIL: 'me@example.com',
	EMAIL: { send }
};
const up = () => Promise.resolve(new Response('{}'));
const down = () => Promise.resolve(new Response('{}', { status: 503 }));

/** The hourly check, with its pauses skipped. Returns its error. */
async function check(settings: Env = env): Promise<unknown> {
	const result = worker.scheduled(null, settings).then(
		() => null,
		(error: unknown) => error
	);
	await vi.runAllTimersAsync();
	return result;
}

beforeEach(() => {
	vi.useFakeTimers();
	vi.stubGlobal('fetch', fetchApi);
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
	vi.resetAllMocks();
});

describe('the hourly check', () => {
	it('is quiet while the API and its database answer', async () => {
		fetchApi.mockImplementation(up);
		expect(await check()).toBeNull();
		expect(fetchApi.mock.calls[0]?.[0]).toEqual(new URL('https://api.example.com/readyz'));
		expect(send).not.toHaveBeenCalled();
	});

	it('forgives a short interruption', async () => {
		fetchApi.mockImplementationOnce(down).mockRejectedValueOnce(new Error('gone'));
		fetchApi.mockImplementation(up);
		expect(await check()).toBeNull();
		expect(send).not.toHaveBeenCalled();
	});

	it('sends one email when the API stays down', async () => {
		fetchApi.mockImplementation(down);
		expect(String(await check())).toContain('503');
		expect(fetchApi).toHaveBeenCalledTimes(3);
		expect(send).toHaveBeenCalledOnce();
		expect(send.mock.calls[0]?.[0]).toMatchObject({ to: 'me@example.com' });
	});

	it('still fails without an address', async () => {
		fetchApi.mockImplementation(down);
		const { ALERT_EMAIL: _, ...rest } = env;
		expect(await check(rest)).toBeInstanceOf(Error);
		expect(send).not.toHaveBeenCalled();
	});
});
