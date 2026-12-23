import { describe, expect, it } from 'vitest';
import type { components } from './api/schema';
import { defaultChoices, failedFiles, mappings, reportLine } from './import';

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
		{ key: 'Synapse', rides: 20, distance: 900_000, last_ride_at: '2026-12-01T08:00:00Z' },
		{ key: 'Old MTB', rides: 8, distance: 300_000, last_ride_at: '2023-05-01T08:00:00Z' },
		{
			key: 'Grinder',
			rides: 2,
			distance: 80_000,
			last_ride_at: '2026-12-10T08:00:00Z',
			suggested_bike_id: 'b1'
		},
		{ key: 'Never ridden', rides: 0, distance: 0 }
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
		expect(mappings(summary, { ...choices, Synapse: 'unassigned' })).toEqual([
			{ key: 'Synapse', action: 'unassigned' },
			{ key: 'Old MTB', action: 'create', retired: true },
			{ key: 'Grinder', action: 'assign', bike_id: 'b1' }
		]);
	});

	it('ignores a suggestion for a bike that is gone', () => {
		expect(defaultChoices(summary, [], now).Grinder).toBe('create');
	});
});

describe('reportLine and failedFiles', () => {
	it('names only what happened', () => {
		const report = {
			created: 3,
			duplicates: 1,
			conflicts: 1,
			skipped: 0,
			failed: 1,
			results: [
				{ file: 'a.fit', outcome: 'created' as const },
				{ file: 'b.txt', outcome: 'failed' as const, code: 'unsupported_file' as const }
			]
		};
		expect(reportLine(report)).toBe(
			'3 rides added · 1 duplicate skipped · 1 to resolve · 1 file failed'
		);
		expect(failedFiles(report)).toEqual(['b.txt: not a FIT, GPX or TCX file']);
		expect(reportLine({ created: 1, duplicates: 0, conflicts: 0, bikes: [] })).toBe('1 ride added');
	});
});
