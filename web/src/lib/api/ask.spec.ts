import { describe, expect, it } from 'vitest';
import { ask, askToRemove, dataOrError } from './ask.js';

const answer = (status: number, body?: unknown) => ({
	response: new Response(null, { status }),
	...(status < 400 ? { data: body } : { error: body })
});
const problem = (status: number, code: string) =>
	answer(status, { title: 'Conflict', status, code });

describe('ask', () => {
	it('hands over the data', async () => {
		expect(await ask(Promise.resolve(answer(200, { id: 'a' })))).toEqual({
			ok: true,
			data: { id: 'a' }
		});
		expect((await ask(Promise.resolve(answer(204)))).ok).toBe(true);
	});

	it('says why the server refused, in the words of the screen if it has some', async () => {
		const refused = problem(409, 'slot_occupied');
		expect(await ask(Promise.resolve(refused))).toMatchObject({
			ok: false,
			message: 'Another part was mounted there at that time. Pick a later date.'
		});
		expect(await ask(Promise.resolve(refused), { slot_occupied: 'Taken.' })).toMatchObject({
			ok: false,
			message: 'Taken.',
			problem: { status: 409, code: 'slot_occupied' }
		});
	});

	it('has a sentence without a connection, too', async () => {
		expect(await ask(Promise.reject(new TypeError('Failed to fetch')))).toMatchObject({
			ok: false,
			message: 'Check your connection and try again.',
			problem: { status: 0 }
		});
	});
});

it('takes something that is gone already as removed', async () => {
	expect((await askToRemove(Promise.resolve(answer(404)))).ok).toBe(true);
	expect((await askToRemove(Promise.resolve(answer(503)))).ok).toBe(false);
});

it('leads to the error page with the status of the answer', () => {
	expect(dataOrError(answer(200, { id: 'a' }))).toEqual({ id: 'a' });
	expect(() => dataOrError(answer(404))).toThrow(expect.objectContaining({ status: 404 }));
});
