import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import { historyRows, partFigures, partLife } from './part-life.js';
import type { PartView } from './part-page.js';
import type { HistoryEntry } from './history.js';

const now = new Date('2026-12-26T12:00:00Z');
const names: Record<string, string> = { g: 'Grinder', c: 'Commuter' };
const point = (at: string, km: number) => ({
	at,
	usage: { distance: km * 1000, moving_time: km * 120 }
});

/** On the Grinder, in stock, then on the Commuter. */
const life = partLife(
	{
		points: [
			point('2026-04-12T10:00:00Z', 0),
			point('2026-06-28T10:00:00Z', 360),
			point('2026-10-24T10:00:00Z', 360),
			point('2026-11-02T10:00:00Z', 360)
		],
		bikes: [
			{ bike_id: 'g', from: '2026-04-12T10:00:00Z', until: '2026-06-28T10:00:00Z' },
			{ bike_id: 'c', from: '2026-11-02T10:00:00Z', until: null }
		]
	},
	(id) => names[id] ?? ''
);

const entry = (id: string, at: string): HistoryEntry => ({
	id,
	at: new Date(at),
	date: '',
	text: id,
	measured: null,
	icon: 'mounted',
	kind: 'mount',
	recordId: id,
	note: '',
	service: null
});

function view(part: Partial<PartView['part']>): PartView {
	return {
		part: {
			...empty.component,
			usage: { distance: 1_240_000, moving_time: 187_200 },
			...part
		},
		services: []
	} as unknown as PartView;
}

describe('historyRows', () => {
	it('says where the part was and how far it had been ridden', () => {
		const rows = historyRows(
			[
				entry('mount-2', '2026-11-02T10:00:00Z'),
				entry('service-1', '2026-10-24T10:00:00Z'),
				entry('unmount-1', '2026-06-28T10:00:00Z'),
				entry('service-0', '2026-06-28T10:00:00Z'),
				entry('mount-1', '2026-04-12T10:00:00Z')
			],
			life
		);
		expect(rows.map((r) => [r.where, r.ridden])).toEqual([
			['Commuter', 360_000],
			['In stock', 360_000],
			// It came off this one.
			['Grinder', 360_000],
			['In stock', 360_000],
			['Grinder', 0]
		]);
	});

	it('leaves the distance open where it is not known', () => {
		expect(historyRows([entry('service-9', '2026-07-01T10:00:00Z')], life)[0]?.ridden).toBeNull();
	});
});

describe('partFigures', () => {
	const place = (part: Partial<PartView['part']>, of = life) =>
		partFigures(view(part), of, 'metric', now)[2];

	it('counts the distance on the bike it is on now', () => {
		expect(place({})).toEqual({ label: 'On Commuter since', value: 'Nov 2, 880 km' });
	});

	it('says since when it is in stock, or that it is new or retired', () => {
		expect(place({}, { ...life, bikes: life.bikes.slice(0, 1) })).toEqual({
			label: 'In stock since',
			value: 'Jun 28'
		});
		expect(place({}, { ...life, bikes: [] })?.value).toBe('Not on a bike yet');
		expect(place({ retired_at: '2026-12-01T10:00:00Z' })).toEqual({
			label: 'Retired',
			value: 'Dec 1'
		});
	});
});
