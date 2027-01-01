import { describe, expect, it } from 'vitest';
import { dropEarly, takeEarly } from './early.js';

const url = 'https://api.example.com/v1/users/me';
const get = { method: 'GET', url };
const answer = new Response('{}');
const early = (value: Response | undefined = answer): Map<string, Promise<Response | undefined>> =>
	new Map([[url, Promise.resolve(value)]]);

describe('takeEarly', () => {
	it('hands out an answer once', async () => {
		const answers = early();
		expect(await takeEarly(get, answers)).toBe(answer);
		expect(await takeEarly(get, answers)).toBeUndefined();
	});

	it('has nothing for other requests', async () => {
		expect(await takeEarly({ method: 'GET', url: `${url}/sessions` }, early())).toBeUndefined();
		expect(await takeEarly(get, new Map())).toBeUndefined();
	});

	it('has nothing when the early request failed', async () => {
		const answers: Window['early'] = new Map([[url, Promise.resolve(undefined)]]);
		expect(await takeEarly(get, answers)).toBeUndefined();
	});

	it('forgets everything when something is changed', async () => {
		const answers = early();
		expect(await takeEarly({ method: 'POST', url }, answers)).toBeUndefined();
		expect(await takeEarly(get, answers)).toBeUndefined();
	});
});

it('dropEarly forgets what nobody took', async () => {
	const answers = early();
	dropEarly(answers);
	expect(await takeEarly(get, answers)).toBeUndefined();
});
