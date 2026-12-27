import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import { setUpRules } from './suggested-rules.js';

type CreateRule = components['schemas']['CreateRule'];

const wanted: CreateRule[] = [
	{ component_id: 'chain', template: 'chain_wax' },
	{ component_id: 'chain', template: 'chain_replace' }
];

const answer = (status: number, body?: unknown): never =>
	({
		response: new Response(null, { status }),
		...(status < 400 ? { data: body } : { error: body })
	}) as never;
const created = (id: string): never => answer(201, { id, kind: 'wax', interval_distance: 400_000 });

describe('setUpRules', () => {
	const post = vi.spyOn(api, 'POST');
	const remove = vi.spyOn(api, 'DELETE');

	beforeEach(() => {
		remove.mockImplementation(() => Promise.resolve(answer(204)));
	});
	afterEach(() => {
		vi.resetAllMocks();
	});

	it('takes back what was made when the connection breaks', async () => {
		post.mockResolvedValueOnce(created('one')).mockRejectedValueOnce(new TypeError('Failed'));
		expect(await setUpRules(wanted, 'metric')).toBe('Check your connection and try again.');
		expect(remove).toHaveBeenCalledOnce();
	});

	it('says how many are left when they cannot be taken back', async () => {
		post.mockResolvedValueOnce(created('one')).mockRejectedValueOnce(new TypeError('Failed'));
		remove.mockRejectedValue(new TypeError('Failed'));
		expect(await setUpRules(wanted, 'metric')).toBe(
			'Only 1 of 2 reminders set up. Check your connection and try again.'
		);
	});

	it('says why when nothing was made', async () => {
		post.mockRejectedValueOnce(new TypeError('Failed'));
		expect(await setUpRules(wanted, 'metric')).toBe('Check your connection and try again.');
		expect(remove).not.toHaveBeenCalled();
	});

	it('undoes all of them, and reports the one that failed', async () => {
		post.mockResolvedValueOnce(created('one')).mockResolvedValueOnce(created('two'));
		const done = await setUpRules(wanted, 'metric');
		remove.mockResolvedValueOnce(answer(204)).mockResolvedValueOnce(answer(503));
		const result = typeof done === 'string' ? undefined : await done.undo?.();
		expect(result?.response.status).toBe(503);
	});
});
