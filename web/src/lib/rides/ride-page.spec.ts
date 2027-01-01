import { afterEach, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { loadRideView } from './ride-page.js';

const get = vi.spyOn(api, 'GET');
const ride = { data: { id: 'a' }, response: new Response() } as never;
const failed = (status: number): never => ({ response: new Response(null, { status }) }) as never;

afterEach(() => {
	get.mockReset();
});

it('shows a ride also when its effects could not be loaded', async () => {
	get.mockResolvedValueOnce(ride).mockResolvedValueOnce(failed(503));
	expect(await loadRideView(fetch, 'a')).toEqual({ ride: { id: 'a' }, effects: null });
});

it('says whether the ride is missing or the server has a problem', async () => {
	get.mockResolvedValueOnce(failed(404)).mockResolvedValueOnce(failed(404));
	await expect(loadRideView(fetch, 'a')).rejects.toMatchObject({ status: 404 });
	get.mockResolvedValueOnce(failed(503)).mockResolvedValueOnce(ride);
	await expect(loadRideView(fetch, 'a')).rejects.toMatchObject({ status: 503 });
});
