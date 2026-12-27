import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import {
	limitChoices,
	limitScale,
	limitText,
	ownLimitText,
	parseLimit,
	undoLimit,
	wornText
} from './wear-limit.js';

type Wear = components['schemas']['Wear'];

const now = new Date('2026-12-27T12:00:00Z');
const maker = {
	...empty.limit,
	source: 'manufacturer' as const,
	maker: 'SRAM',
	threshold: 0.8,
	approved_tool: true
};
const ours = {
	...empty.limit,
	source: 'partcycle' as const,
	threshold: 0.5,
	speeds: 'from_11' as const
};
const own = {
	...empty.limit,
	source: 'own' as const,
	threshold: 0.65,
	set_at: '2026-12-20T10:00:00Z'
};
/** Wears 0.2 % in 1,000 km. */
const chain: Wear = {
	kind: 'chain_elongation',
	unit: 'percent',
	direction: 'grows',
	new_value: 0,
	limit: 0.8,
	limit_source: 'manufacturer',
	limits: [maker, ours],
	first: { value: 0.35, measured_at: '2026-10-03T10:00:00Z', distance: 1_800_000 },
	latest: { value: 0.52, measured_at: '2026-12-20T10:00:00Z', distance: 2_600_000 },
	worn: false
};
const tire: Wear = {
	...chain,
	kind: 'tread_depth',
	unit: 'mm',
	direction: 'shrinks',
	new_value: null,
	limit: null,
	limit_source: null,
	limits: [],
	first: { value: 3, measured_at: '2026-06-01T10:00:00Z', distance: 0 },
	latest: { value: 2, measured_at: '2026-12-20T10:00:00Z', distance: 2_000_000 }
};
const today = { ridden: 2_700_000, units: 'metric' as const, now };

describe('limitChoices', () => {
	it('says whose limit it is and how far away', () => {
		expect(limitChoices({ ...chain, limits: [maker, ours, own] }, today)).toEqual([
			{
				source: 'manufacturer',
				label: 'Manufacturer',
				note: 'SRAM, approved checker',
				value: '0.80 %',
				away: 'in 1,300 km'
			},
			{
				source: 'partcycle',
				label: 'Our recommendation',
				note: 'General value, 11-speed and up',
				value: '0.50 %',
				away: 'reached'
			},
			{
				source: 'own',
				label: 'Your own',
				note: 'Set on Dec 20',
				value: '0.65 %',
				away: 'in 600 km'
			}
		]);
		expect(limitChoices(chain, { ...today, dense: true })[0]?.note).toBe('Approved checker');
	});

	it('says what is missing', () => {
		expect(limitChoices(tire, today).map(({ note, value }) => [note, value])).toEqual([
			['No value, go by eye', null],
			['Not set yet', null]
		]);
	});

	it('knows when ours is the one of the maker', () => {
		const same = { ...chain, limits: [maker, { ...ours, threshold: 0.8, speeds: null }] };
		expect(limitChoices(same, today)[1]?.note).toBe('General value, same as the manufacturer');
	});
});

describe('limitScale', () => {
	it('fills with the wear since the part was new', () => {
		const scale = limitScale(chain);
		expect(scale).toMatchObject({ due: 1 });
		expect(scale?.used).toBeCloseTo(0.65);
		expect(scale?.marks.map(({ source, active }) => [source, active])).toEqual([
			['manufacturer', true],
			['partcycle', false]
		]);
		expect(scale?.marks[1]?.at).toBeCloseTo(0.625);
	});

	it('starts a shrinking part at its first measurement', () => {
		const limited = { ...tire, limit: 1, limit_source: 'own' as const };
		expect(limitScale(limited)).toMatchObject({ used: 0.5, due: 1 });
	});

	it('has no bar without a limit or a start', () => {
		expect(limitScale(tire)).toBeNull();
		const unmeasured = { ...tire, first: null, latest: null };
		expect(limitScale({ ...unmeasured, limit: 1, limit_source: 'own' })).toBeNull();
	});
});

describe('the own limit', () => {
	it('starts from theirs, else from the active one', () => {
		expect(ownLimitText({ ...chain, limits: [maker, own] })).toBe('0.65');
		expect(ownLimitText(chain)).toBe('0.80');
		expect(ownLimitText(tire)).toBe('');
	});

	it('reads both decimal separators and nothing else', () => {
		expect(['0.65', '0,65', '1.555', '', '0', '-1', 'x'].map(parseLimit)).toEqual([
			0.65,
			0.65,
			1.555,
			null,
			null,
			null,
			null
		]);
	});

	it('says when it is reached', () => {
		const text = (limit: number) => wornText(chain, limit, 2_700_000, 'metric');
		expect(text(0.65)).toBe('Worn in about 600 km');
		expect(text(0.4)).toBe('Worn at once');
		expect(wornText({ ...tire, latest: tire.first }, 1, 0, 'metric')).toBe('');
	});

	it('says what counts now', () => {
		expect(limitText(chain)).toBe('Limit now 0.80 %');
		expect(limitText({ ...tire, kind: 'rotor_thickness', limit: 1.55 })).toBe('Limit now 1.55 mm');
	});
});

it('takes a change back', () => {
	expect(undoLimit(chain)).toEqual({ source: 'manufacturer', threshold: null });
	expect(undoLimit(tire)).toEqual({ threshold: null });
	const kept = { ...chain, limits: [maker, own] };
	expect(undoLimit(kept)).toEqual({ source: 'manufacturer' });
	expect(undoLimit({ ...kept, limit: 0.65, limit_source: 'own' })).toEqual({ threshold: 0.65 });
});
