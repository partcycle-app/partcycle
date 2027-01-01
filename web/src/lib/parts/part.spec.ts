import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import { wearRow } from './part.js';

const now = new Date('2026-12-19T12:00:00Z');

describe('wearRow', () => {
	const chain = {
		kind: 'chain_elongation' as const,
		unit: 'percent' as const,
		direction: 'grows' as const,
		new_value: 0,
		limit: 0.5,
		limit_source: 'partcycle' as const,
		limits: [{ ...empty.limit, source: 'partcycle' as const, threshold: 0.5 }],
		first: { value: 0.1, measured_at: '2026-11-02T10:00:00Z', distance: 400_000 },
		latest: { value: 0.25, measured_at: '2026-12-10T10:00:00Z', distance: 1_000_000 },
		worn: false
	};

	it('shows the latest value and the limit', () => {
		expect(wearRow(chain, now)).toEqual({
			label: 'Elongation',
			value: '0.25 %',
			note: 'Limit 0.50 %',
			measured: 'Dec 10',
			status: 'ok'
		});
	});

	it('starts shrinking parts at their first measurement', () => {
		const pads = {
			...chain,
			kind: 'pad_thickness' as const,
			unit: 'mm' as const,
			direction: 'shrinks' as const,
			new_value: null,
			limit: 0.5,
			first: { value: 4, measured_at: '2026-06-01T10:00:00Z', distance: 0 },
			latest: { value: 1, measured_at: '2026-12-10T10:00:00Z', distance: 900_000 }
		};
		expect(wearRow(pads, now)).toMatchObject({
			status: 'soon'
		});
	});

	it('says what is missing', () => {
		expect(wearRow({ ...chain, kind: 'tread_depth', limit: null }, now)).toMatchObject({
			note: 'No limit',
			measured: 'Dec 10',
			status: 'ok'
		});
		expect(wearRow({ ...chain, first: null, latest: null }, now)).toMatchObject({
			value: 'Not measured',
			note: 'Limit 0.50 %',
			measured: null
		});
	});
});
