import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { defaultChoices, mappings, reportRows } from './import.js';

type StravaSummary = components['schemas']['StravaSummary'];

const now = new Date('2026-12-21T12:00:00Z');

const summary: StravaSummary = {
	rides: 30,
	already_imported: 0,
	conflicts: 0,
	without_gear: 2,
	not_rides: 0,
	implausible: 0,
	unreadable: 0,
	bikes: [
		{
			...empty.stravaBike,
			key: 'Synapse',
			rides: 20,
			distance: 900_000,
			last_ride_at: '2026-12-01T08:00:00Z'
		},
		{
			...empty.stravaBike,
			key: 'Old MTB',
			rides: 8,
			distance: 300_000,
			last_ride_at: '2023-05-01T08:00:00Z'
		},
		{
			...empty.stravaBike,
			key: 'Grinder',
			rides: 2,
			distance: 80_000,
			last_ride_at: '2026-12-10T08:00:00Z',
			suggested_bike_id: 'b1'
		},
		{ ...empty.stravaBike, key: 'Never ridden', rides: 0, distance: 0 }
	]
};

describe('defaultChoices and mappings', () => {
	it('assigns suggested bikes, retires old ones, skips bikes without rides', () => {
		const choices = defaultChoices(summary, [{ id: 'b1' }], now);
		expect(choices).toMatchObject({
			Synapse: 'create',
			'Old MTB': 'create_retired',
			Grinder: 'bike:b1'
		});
		// The Synapse was going to be a new road bike before it was left out.
		const types = { Synapse: 'road', 'Old MTB': 'hardtail' } as const;
		expect(mappings(summary, { ...choices, Synapse: 'unassigned' }, types)).toEqual([
			{ key: 'Synapse', action: 'unassigned' },
			{ key: 'Old MTB', action: 'create', retired: true, bike_type: 'hardtail' },
			{ key: 'Grinder', action: 'assign', bike_id: 'b1' }
		]);
	});

	it('ignores a suggestion for a bike that is gone', () => {
		expect(defaultChoices(summary, [], now).Grinder).toBe('create');
	});
});

describe('reportRows', () => {
	it('names only what happened', () => {
		const report = {
			created: 3,
			duplicates: 1,
			conflicts: 1,
			skipped: 0,
			failed: 1,
			results: [
				{
					file: 'a.fit',
					outcome: 'created' as const,
					activity_id: 'a',
					conflict_id: null,
					code: null
				},
				{
					file: 'b.txt',
					outcome: 'failed' as const,
					activity_id: null,
					conflict_id: null,
					code: 'unsupported_file' as const
				}
			]
		};
		expect(reportRows(report, '6 files').map((row) => [row.title, row.note])).toEqual([
			['3 rides added', 'From 6 files'],
			['1 ride already there', 'Skipped'],
			['1 file not imported', 'b.txt: not a FIT, GPX or TCX file']
		]);
		expect(
			reportRows({ created: 1, duplicates: 0, conflicts: 0, bikes: [] }, 'the Strava export')
		).toEqual([{ kind: 'added', title: '1 ride added', note: 'From the Strava export' }]);
	});
});
