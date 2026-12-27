import { describe, expect, it } from 'vitest';
import { toProblem } from './problem.js';

describe('toProblem', () => {
	it('keeps a problem details body with its extensions', () => {
		const body = {
			type: 'https://example.com/problems/validation',
			title: 'Invalid request',
			status: 422,
			detail: 'The name is missing.',
			errors: [{ field: 'name' }]
		};
		expect(toProblem(body, 422)).toEqual(body);
	});

	it('defaults the type of a problem without one', () => {
		expect(toProblem({ title: 'Not found', status: 404 }, 404)).toMatchObject({
			type: 'about:blank',
			title: 'Not found',
			status: 404
		});
	});

	it('turns anything else into a generic problem', () => {
		expect(toProblem('<html>Bad gateway</html>', 502)).toMatchObject({
			type: 'about:blank',
			title: 'Unexpected response',
			status: 502
		});
		expect(toProblem(null, 0).status).toBe(0);
	});

	it('says in a sentence what the code means', () => {
		const problem = { title: 'Conflict', status: 409, code: 'slot_occupied' };
		expect(toProblem(problem, 409).detail).toBe(
			'Another part was mounted there at that time. Pick a later date.'
		);
	});

	it('has a sentence for every status, never the name of the status', () => {
		for (const status of [400, 401, 403, 404, 409, 413, 422, 429, 500, 503]) {
			const { detail } = toProblem({ title: 'Title', status, code: 'unheard_of' }, status);
			expect(detail).toMatch(/^[A-Z].+\.$/);
		}
		expect(toProblem('<html>Bad gateway</html>', 502).detail).toContain('on our side');
	});
});
