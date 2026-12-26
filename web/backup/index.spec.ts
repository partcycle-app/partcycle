import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// Only exists in Cloudflare's runtime. Its classes keep what they are given.
vi.mock('cloudflare:workers', () => {
	class Base {
		protected ctx: unknown;
		protected env: unknown;
		constructor(ctx: unknown, env: unknown) {
			this.ctx = ctx;
			this.env = env;
		}
	}
	return { DurableObject: Base, WorkerEntrypoint: Base, WorkflowEntrypoint: Base };
});
const { Backup, Database, Upload } = await import('./index.js');

/** Only the parts that a test needs, for a parameter of any type. */
function fake(parts: unknown): never {
	return parts as never;
}

beforeEach(() => {
	vi.useFakeTimers({ now: new Date('2027-01-02T02:23:45Z') });
});
afterEach(() => {
	vi.useRealTimers();
});

describe('the nightly run', () => {
	const send = vi.fn<(message: unknown) => Promise<void>>();
	const backUp = vi.fn<() => Promise<string>>();
	const jurisdiction = vi.fn(() => ({ getByName: () => ({ backUp }) }));
	const step = fake({
		do: (_name: string, ...rest: unknown[]) => (rest.at(-1) as () => Promise<unknown>)()
	});
	const run = (env: object) =>
		new Backup(fake({}), fake({ DATABASE: { jurisdiction }, EMAIL: { send }, ...env })).run(
			fake({}),
			step
		);
	afterEach(() => {
		vi.clearAllMocks();
	});

	it('stays in the EU and is quiet when it works', async () => {
		backUp.mockResolvedValueOnce('a.dump');
		expect(await run({ ALERT_EMAIL: 'me@example.com' })).toBe('a.dump');
		expect(jurisdiction).toHaveBeenCalledWith('eu');
		expect(send).not.toHaveBeenCalled();
	});

	it('sends an email when it fails, and fails', async () => {
		backUp.mockRejectedValueOnce(new Error('exit code 1'));
		await expect(run({ ALERT_EMAIL: 'me@example.com' })).rejects.toThrow('exit code 1');
		expect(send).toHaveBeenCalledOnce();
		expect(send.mock.calls[0]?.[0]).toMatchObject({ to: 'me@example.com' });
	});

	it('still fails without an address', async () => {
		backUp.mockRejectedValueOnce(new Error('exit code 1'));
		await expect(run({})).rejects.toThrow('exit code 1');
		expect(send).not.toHaveBeenCalled();
	});
});

describe('the container', () => {
	function setUp({ running = false, secret = 'postgresql://db' } = {}) {
		let end: { resolve: () => void; reject: (error: unknown) => void } | undefined;
		const container = {
			running,
			images: { backup: 'image' },
			start: vi.fn<(options: unknown) => void>(),
			destroy: vi.fn((error?: unknown) => {
				end?.reject(error);
				return Promise.resolve();
			}),
			interceptOutboundHttp: vi.fn(() => Promise.resolve()),
			monitor: () =>
				new Promise<void>((resolve, reject) => {
					end = { resolve, reject };
				})
		};
		const upload = vi.fn<(options: unknown) => void>();
		const database = new Database(
			fake({ container, exports: { Upload: upload } }),
			fake({ DATABASE_URL: secret })
		);
		return { container, upload, database, finish: () => end?.resolve() };
	}

	it('names the dump after the time', async () => {
		const { container, upload, database, finish } = setUp();
		const result = database.backUp();
		await vi.advanceTimersByTimeAsync(60_000);
		finish();
		expect(await result).toBe('partcycle-2027-01-02T0223Z.dump');
		expect(upload).toHaveBeenCalledWith({ props: { key: 'partcycle-2027-01-02T0223Z.dump' } });
		expect(container.destroy).not.toHaveBeenCalled();
		expect(vi.getTimerCount()).toBe(0);
	});

	it('is stopped when it takes too long', async () => {
		const { container, database } = setUp();
		const result = expect(database.backUp()).rejects.toThrow('too long');
		await vi.advanceTimersByTimeAsync(15 * 60_000);
		await result;
		expect(container.destroy).toHaveBeenCalledOnce();
	});

	it('replaces one that was left over', async () => {
		const { container, database, finish } = setUp({ running: true });
		const result = database.backUp();
		await vi.advanceTimersByTimeAsync(0);
		finish();
		await result;
		expect(container.destroy).toHaveBeenCalledOnce();
		expect(container.start).toHaveBeenCalledOnce();
	});

	it('does not start without the secret', async () => {
		const { container, database } = setUp({ secret: '' });
		await expect(database.backUp()).rejects.toThrow('DATABASE_URL');
		expect(container.start).not.toHaveBeenCalled();
	});
});

describe('the upload', () => {
	const put = vi.fn<(key: string, body: unknown, options: unknown) => Promise<void>>();
	const upload = new Upload(fake({ props: { key: 'a.dump' } }), fake({ BUCKET: { put } }));
	const send = (headers: Record<string, string>) =>
		upload.fetch(
			new Request('http://upload.internal/other', { method: 'PUT', body: 'dump', headers })
		);
	afterEach(() => {
		put.mockClear();
	});

	it('is stored under the given name only, with its checksum', async () => {
		expect((await send({ Checksum: 'abc' })).status).toBe(201);
		expect(put).toHaveBeenCalledExactlyOnceWith('a.dump', expect.anything(), { sha256: 'abc' });
	});

	it('needs a checksum', async () => {
		expect((await send({})).status).toBe(400);
		expect(put).not.toHaveBeenCalled();
	});

	it('cannot be read back', async () => {
		expect((await upload.fetch(new Request('http://upload.internal/'))).status).toBe(405);
		expect(put).not.toHaveBeenCalled();
	});
});
