import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { forgetLists } from '#lib/shared/data.js';
import { upload } from './import.js';

vi.mock(import('#lib/shared/data.js'), async (original) => ({
	...(await original()),
	forgetLists: vi.fn()
}));

/** Stands in for the browser's own: a test decides what comes back. */
class FakeRequest {
	static last: FakeRequest;
	upload: { onprogress?: (event: Partial<ProgressEvent>) => void } = {};
	onload = (): void => undefined;
	onerror = (): void => undefined;
	withCredentials = false;
	status = 0;
	response: unknown = null;
	open = vi.fn();
	setRequestHeader = vi.fn();
	send = vi.fn();

	constructor() {
		FakeRequest.last = this;
	}

	answer(status: number, response: unknown): void {
		Object.assign(this, { status, response });
		this.onload();
	}
}

beforeEach(() => {
	vi.stubGlobal('XMLHttpRequest', FakeRequest);
	vi.mocked(forgetLists).mockClear();
});
afterEach(() => {
	vi.unstubAllGlobals();
});

it('tells how far it is, then what came back', async () => {
	const shares: number[] = [];
	const result = upload('/v1/activities/import', new FormData(), (share) => shares.push(share));
	const request = FakeRequest.last;
	expect(request.withCredentials).toBe(true);
	request.upload.onprogress?.({ lengthComputable: true, loaded: 1, total: 4 });
	request.upload.onprogress?.({ lengthComputable: false, loaded: 2, total: 0 });
	request.answer(200, { created: 1 });
	expect(await result).toEqual({ data: { created: 1 } });
	expect(shares).toEqual([0.25]);
	// New rides change the distances of all bikes and parts.
	expect(forgetLists).toHaveBeenCalledOnce();
});

it('has a reason for every failure, also without the API behind it', async () => {
	const attempt = (then: (request: FakeRequest) => void): ReturnType<typeof upload> => {
		const result = upload('/v1/strava-imports/parsed', '{}', () => undefined);
		then(FakeRequest.last);
		return result;
	};
	expect(
		await attempt((request) => {
			request.answer(409, { title: 'Conflict', status: 409, code: 'import_running' });
		})
	).toMatchObject({ problem: { status: 409, code: 'import_running' } });
	// A proxy's page is no JSON, so the browser hands over null.
	expect(
		await attempt((request) => {
			request.answer(502, null);
		})
	).toMatchObject({ problem: { status: 502 } });
	expect(
		await attempt((request) => {
			request.onerror();
		})
	).toMatchObject({ problem: { status: 0, detail: 'Check your connection and try again.' } });
	expect(forgetLists).toHaveBeenCalledTimes(3);
});
