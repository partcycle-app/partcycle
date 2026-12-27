import { describe, expect, it } from 'vitest';
import { wearRow } from './part.js';

const now = new Date('2026-12-19T12:00:00Z');

describe('wearRow', () => {
	const chain = {
		kind: 'chain_elongation' as const,
		unit: 'percent' as const,
		direction: 'grows' as const,
		new_value: 0,
		limit: 0.5,
		first: { value: 0.1, measured_at: '2026-11-02T10:00:00Z' },
		latest: { value: 0.25, measured_at: '2026-12-10T10:00:00Z' },
		worn: false
	};

	it('says what is left between a new part and the limit', () => {
		expect(wearRow(chain, now)).toEqual({
			label: 'Elongation',
			value: '0.25 %',
			note: 'Limit 0.50 %, Dec 10',
			left: 0.5,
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
			first: { value: 4, measured_at: '2026-06-01T10:00:00Z' },
			latest: { value: 1, measured_at: '2026-12-10T10:00:00Z' }
		};
		expect(wearRow(pads, now)).toMatchObject({
			left: 1 - 3 / 3.5,
			status: 'soon'
		});
	});

	it('has no bar without a limit or a measurement', () => {
		expect(wearRow({ ...chain, kind: 'tread_depth', limit: null }, now)).toMatchObject({
			left: null,
			note: 'Dec 10'
		});
		expect(wearRow({ ...chain, first: null, latest: null }, now)).toMatchObject({
			left: null,
			value: 'Not measured',
			note: 'Limit 0.50 %'
		});
	});
});
