import { describe, expect, it } from 'vitest';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { buildEffects } from './ride-effects.js';

type Schemas = components['schemas'];
type PartEffect = Schemas['PartEffect'];
type RuleStatus = Schemas['RuleStatus'];

const at = new Date(2026, 11, 21, 18);
const now = new Date(2026, 11, 24, 9);

/** A rule every `every` km with `ridden` km on it. */
function status(ridden: number, every: number): RuleStatus {
	return {
		...empty.status,
		counted_from: new Date(2026, 10, 2).toISOString(),
		distance: ridden * 1000,
		moving_time: ridden * 120,
		deferred: { count: 0, distance: 0, moving_time: 0, days: 0 },
		remaining_distance: (every - ridden) * 1000,
		limiting: 'distance',
		progress: ridden / every,
		due: ridden >= every
	};
}

function rule(
	kind: Schemas['ServiceKind'],
	before: number,
	after: number,
	every: number,
	resetBy: Date | null = null
): Schemas['RuleEffect'] {
	return {
		...empty.intervals,
		id: `${kind}-${String(every)}`,
		kind,
		interval_distance: every * 1000,
		before: status(before, every),
		after: status(after, every),
		reset_by: resetBy === null ? null : { service_id: 's', performed_at: resetBy.toISOString() }
	};
}

function part(
	id: string,
	type: Schemas['ComponentType'],
	rules: Schemas['RuleEffect'][] = [],
	counted = true
): PartEffect {
	return {
		id,
		type,
		name: id,
		parent_id: 'bike',
		slot: type,
		counted: counted ? { distance: 38_000, moving_time: 5640 } : null,
		usage_after: { distance: 1_240_000, moving_time: 187_200 },
		rules
	};
}

const build = (parts: PartEffect[]) => buildEffects({ parts }, 'metric', at, now);

describe('buildEffects', () => {
	it('says what the ride made due and what was left before', () => {
		const { first } = build([part('Chain B', 'chain', [rule('wax', 472, 510, 500)])]);
		expect(first).toEqual([
			{
				id: 'Chain B',
				isBike: false,
				type: 'chain',
				name: 'Chain B',
				note: 'Wax, was 28\u00a0km',
				status: 'due',
				value: '10 km over',
				left: 0,
				share: { used: 1.02, ride: 0.076, label: '8%' }
			}
		]);
	});

	it('says how much of the interval the ride took', () => {
		const share = (effect: Schemas['RuleEffect']) =>
			build([part('Chain B', 'chain', [effect])]).first[0]?.share;
		expect(share(rule('wax', 100, 200, 400))).toEqual({ used: 0.5, ride: 0.25, label: '25%' });
		expect(share(rule('replace', 100, 110, 5000))?.label).toBe('<1%');

		// Pushed back by 100 km, the ride is a smaller part of it.
		const pushed = rule('wax', 100, 200, 400);
		pushed.after.remaining_distance = 300_000;
		expect(share(pushed)).toEqual({ used: 0.4, ride: 0.2, label: '20%' });

		const hours = rule('lower_leg_service', 100, 200, 400);
		hours.before.moving_time = 36_000;
		hours.after = { ...hours.after, limiting: 'moving_time', moving_time: 45_000 };
		hours.after.remaining_moving_time = 135_000;
		expect(share(hours)).toEqual({ used: 0.25, ride: 0.05, label: '5%' });
	});

	it('gives a ride no share where the days run out first', () => {
		const days = rule('wax', 100, 200, 400);
		days.after = { ...days.after, limiting: 'days', progress: 0.7 };
		expect(build([part('Chain B', 'chain', [days])]).first[0]?.share).toEqual({
			used: 0.7,
			ride: 0,
			label: null
		});
	});

	it('takes the rule of a part that is closest to due', () => {
		const { first } = build([
			part('Chain B', 'chain', [rule('replace', 1202, 1240, 3000), rule('wax', 100, 460, 500)])
		]);
		expect(first[0]?.note).toBe('Wax, was 400\u00a0km');
		expect(first[0]?.status).toBe('soon');
	});

	it('names the service that came later, only for what was due or soon', () => {
		const waxed = new Date(2026, 11, 22, 10);
		const { first } = build([
			part('Chain B', 'chain', [rule('wax', 484, 539, 500, waxed)]),
			part('Cassette', 'cassette', [rule('replace', 100, 138, 8000, waxed)])
		]);
		expect(first.map((row) => row.note)).toEqual([
			'Wax, was 16\u00a0km. Waxed Dec 22',
			'Replace, was 7,900\u00a0km'
		]);
	});

	it('says nothing about before when nothing changed or it was over already', () => {
		const { first } = build([
			part('a', 'chain', [rule('wax', 510, 548, 500)]),
			part('b', 'chain', [rule('wax', 500, 538, 500)]),
			part('c', 'chain', [rule('wax', 100, 100.2, 500)])
		]);
		expect(first.map((row) => row.note)).toEqual([
			'Wax, was 10\u00a0km over',
			'Wax, was due',
			'Wax'
		]);
	});

	it('shows three parts, or all that are due or soon', () => {
		const ok = ['a', 'b', 'c', 'd'].map((id, i) =>
			part(id, 'cassette', [rule('replace', 100 * i, 100 * (i + 1), 3000)])
		);
		const few = build([part('bare', 'bearing'), ...ok]);
		expect(few.first.map((row) => row.id)).toEqual(['d', 'c', 'b']);
		expect(few.rest.map((row) => row.id)).toEqual(['a', 'bare']);
		expect(few.rest[1]).toMatchObject({
			note: 'Bearing',
			value: '1,240 km ridden',
			left: null,
			share: null
		});

		const soon = ['s1', 's2', 's3', 's4'].map((id) =>
			part(id, 'tire', [rule('replace', 2600, 2700, 3000)])
		);
		expect(build([...ok, ...soon]).first.map((row) => row.id)).toEqual(['s1', 's2', 's3', 's4']);
	});

	it('keeps parts apart that do not count the ride', () => {
		const { first, rest, uncounted } = build([
			part('Chain B', 'chain', [rule('wax', 431, 453, 500)]),
			part('Race King', 'tire', [], false)
		]);
		expect(first).toHaveLength(1);
		expect(rest).toEqual([]);
		expect(uncounted.map((row) => row.name)).toEqual(['Race King']);
	});

	it('lists the bike only for its own rules, as the frame', () => {
		expect(build([part('Grinder', 'bike')])).toEqual({ first: [], rest: [], uncounted: [] });
		const { first } = build([part('Grinder', 'bike', [rule('check', 10, 48, 5000)])]);
		expect(first[0]).toMatchObject({ name: 'Frame', isBike: true });
	});
});
