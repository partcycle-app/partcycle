import { beforeEach, expect, it, vi } from 'vitest';
import type { components } from '#lib/api/schema.js';
import { FileUpload } from './file-upload.svelte.js';
import { upload } from './import.js';

vi.mock('$app/navigation', () => ({ refreshAll: () => Promise.resolve() }));
vi.mock(import('./import.js'), async (original) => ({ ...(await original()), upload: vi.fn() }));

type Answer = Awaited<ReturnType<typeof upload>>;

const send = vi.mocked(upload);
const added = (created: number): Answer => {
	const report: components['schemas']['ImportReport'] = {
		created,
		duplicates: 0,
		conflicts: 0,
		skipped: 0,
		failed: 0,
		results: []
	};
	return { data: report };
};
const refused = (status: number, code?: string): Answer => ({
	problem: { type: 'about:blank', title: 'Refused', status, ...(code && { code }) }
});
const ride = (name: string): File => new File(['<gpx/>'], name);
const sent = (call: number): FormData => send.mock.calls[call]?.[1] as FormData;

beforeEach(() => {
	send.mockReset();
});

it('uploads what is added meanwhile afterwards, each to the bike chosen for it', async () => {
	const files = new FileUpload();
	const first = Promise.withResolvers<Answer>();
	send.mockReturnValueOnce(first.promise).mockResolvedValueOnce(added(2));
	const run = files.upload([ride('a.gpx')], 'grinder');
	send.mock.calls[0]?.[2](0.405);
	expect(files.progress).toBe('Uploading 40 %');

	expect(await files.upload([ride('b.gpx'), ride('c.gpx')], 'none')).toBe(false);
	expect(files.progress).toBe('Uploading 40 %, then 2 more');
	expect(send).toHaveBeenCalledOnce();

	first.resolve(added(1));
	expect(await run).toBe(true);
	expect([sent(0).get('bike_id'), sent(0).get('unassigned')]).toEqual(['grinder', null]);
	expect([sent(1).get('bike_id'), sent(1).get('unassigned')]).toEqual([null, 'true']);
	expect(sent(1).getAll('files')).toHaveLength(2);
	expect(files.last).toMatchObject({ files: 3, report: { created: 3 } });
	expect(files.busy).toBe(false);
});

it('goes on with the next files when some were refused, and still says why', async () => {
	const files = new FileUpload();
	send.mockResolvedValueOnce(refused(413)).mockResolvedValueOnce(added(1));
	const run = files.upload([ride('a.gpx')], 'default');
	void files.upload([ride('b.gpx')], 'default');
	expect(await run).toBe(true);
	expect(files.error).toContain('Too much at once');
	expect(files.last).toMatchObject({ files: 1 });
});

it('is free again after a failure, and forgets it with the next upload', async () => {
	const files = new FileUpload();
	send.mockResolvedValueOnce(refused(503, 'uploads_busy'));
	expect(await files.upload([ride('a.gpx')], 'default')).toBe(false);
	expect(files.error).toContain('Try again in a minute');
	expect([files.busy, files.last]).toEqual([false, null]);

	send.mockResolvedValueOnce(added(1));
	expect(await files.upload([ride('a.gpx')], 'default')).toBe(true);
	expect(files.error).toBeNull();
});
