import { describe, expect, it } from 'vitest';
import { toProblem } from './problem';

describe('toProblem', () => {
	it('keeps a problem details body with its extensions', () => {
		const body = {
			type: 'https://example.com/problems/validation',
			title: 'Invalid request',
			status: 422,
			errors: [{ field: 'name' }]
		};
		expect(toProblem(body, 422)).toEqual(body);
	});

	it('defaults the type of a problem without one', () => {
		expect(toProblem({ title: 'Not found', status: 404 }, 404)).toEqual({
			type: 'about:blank',
			title: 'Not found',
			status: 404
		});
	});

	it('turns anything else into a generic problem', () => {
		expect(toProblem('<html>Bad gateway</html>', 502)).toEqual({
			type: 'about:blank',
			title: 'Unexpected response',
			status: 502
		});
		expect(toProblem(null, 0).status).toBe(0);
	});
});
