import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { formatAgo, gearChoices, gearMappings, linkError, statusLine } from './intervals.js';

type Connection = components['schemas']['Connection'];

const now = new Date('2026-12-24T12:00:00Z');

const connection = (change: Partial<Connection> = {}): Connection => ({
	...empty.connection,
	provider: 'intervals',
	account_id: 'i1',
	method: 'oauth',
	connected_at: '2026-12-01T00:00:00Z',
	status: 'active',
	synced_at: '2026-12-24T11:48:00Z',
	withheld_rides: 0,
	gear: [],
	...change
});

const gear = (
	key: string,
	change: Partial<Connection['gear'][number]> = {}
): Connection['gear'][number] => ({
	...empty.gear,
	key,
	retired: false,
	unassigned_rides: 0,
	...change
});

describe('formatAgo', () => {
	it.each([
		['2026-12-24T11:59:30Z', 'just now'],
		// The server's clock may be a little ahead.
		['2026-12-24T12:00:05Z', 'just now'],
		['2026-12-24T11:01:00Z', '59 min ago'],
		['2026-12-23T13:00:00Z', '23 h ago'],
		['2026-12-20T12:00:00Z', 'Dec 20']
	])('%s: %s', (date, text) => {
		expect(formatAgo(new Date(date), now)).toBe(text);
	});
});

describe('statusLine', () => {
	it('says what matters most', () => {
		expect(statusLine(connection(), now)).toBe('Synced 12 min ago');
		expect(statusLine(connection({ synced_at: null }), now)).toContain('first sync');
		expect(statusLine(connection({ status: 'setup' }), now)).toContain('choose your bikes');
		expect(statusLine(connection({ sync_error: 'unauthorized' }), now)).toContain('connect again');
	});
});

describe('gearChoices', () => {
	const bikes = [
		gear('mapped', { bike_id: 'a' }),
		gear('same-name', { suggested_bike_id: 'b' }),
		gear('new'),
		gear('gone', { retired: true })
	];

	it('guesses before the setup', () => {
		expect(gearChoices(connection({ status: 'setup', gear: bikes }))).toEqual({
			mapped: 'bike:a',
			'same-name': 'bike:b',
			new: 'create',
			gone: 'create_retired'
		});
	});

	it('shows what was chosen afterwards', () => {
		expect(gearChoices(connection({ gear: bikes }))).toEqual({
			mapped: 'bike:a',
			'same-name': 'unassigned',
			new: 'unassigned',
			gone: 'unassigned'
		});
	});
});

it('gearMappings sends every bike', () => {
	expect(
		gearMappings(
			[gear('x'), gear('y'), gear('z')],
			{ x: 'bike:a', y: 'create_retired' },
			{ y: 'road' }
		)
	).toEqual([
		{ key: 'x', action: 'assign', bike_id: 'a' },
		{ key: 'y', action: 'create', retired: true, bike_type: 'road' },
		{ key: 'z', action: 'unassigned' }
	]);
});

it('linkError tells a wrong key from a failed redirect', () => {
	const problem = { type: 'about:blank', title: 'Unprocessable', status: 422 };
	expect(linkError({ ...problem, code: 'provider_rejected' }, 'api_key')).toContain('API key');
	expect(linkError({ ...problem, code: 'provider_rejected' }, 'oauth')).toContain('access');
	expect(linkError(problem, 'oauth')).toBe('Unprocessable');
});
