import { describe, expect, it } from 'vitest';
import type { PartGroup, PartRow } from './rows.js';
import { nextSort, searchGroups, sortRows } from './table.js';

function row(name: string, values: Partial<PartRow> = {}): PartRow {
	return {
		id: name,
		name,
		type: 'chain',
		label: 'Chain',
		status: 'ok',
		note: '',
		value: '',
		left: 0.5,
		used: 0.5,
		next: 'Wax',
		nextKind: 'wax',
		remaining: null,
		distance: 0,
		lastService: null,
		task: null,
		isBike: false,
		serviceable: true,
		suggested: false,
		...values
	};
}

const names = (rows: PartRow[]) => rows.map((r) => r.name);

describe('nextSort', () => {
	it('sorts one way, then the other, then goes back to the groups', () => {
		const first = nextSort(null, 'name');
		expect(first).toEqual({ key: 'name', descending: false });
		const second = nextSort(first, 'name');
		expect(second).toEqual({ key: 'name', descending: true });
		expect(nextSort(second, 'name')).toBeNull();
	});

	it('starts with the most ridden, and over with another column', () => {
		expect(nextSort({ key: 'name', descending: true }, 'ridden')).toEqual({
			key: 'ridden',
			descending: true
		});
	});
});

describe('sortRows', () => {
	it('puts the most overdue first', () => {
		const rows = [
			row('a little', { left: 0, used: 1.1, status: 'due' }),
			row('a lot', { left: 0, used: 3, status: 'due' })
		];
		expect(names(sortRows(rows, { key: 'left', descending: false }))).toEqual([
			'a lot',
			'a little'
		]);
	});

	it('puts due before soon before the rest, parts without rules last', () => {
		const rows = [
			row('no rules', { left: null }),
			row('ok', { left: 0.3 }),
			row('soon', { left: 0.2, status: 'soon' }),
			row('due', { left: 0, status: 'due' })
		];
		expect(names(sortRows(rows, { key: 'left', descending: false }))).toEqual([
			'due',
			'soon',
			'ok',
			'no rules'
		]);
		expect(names(sortRows(rows, { key: 'left', descending: true }))).toEqual([
			'ok',
			'soon',
			'due',
			'no rules'
		]);
	});

	it('sorts numbers in names as numbers, and equal values by name', () => {
		const rows = [row('Chain 10'), row('Chain 9')];
		expect(names(sortRows(rows, { key: 'name', descending: false }))).toEqual([
			'Chain 9',
			'Chain 10'
		]);
		expect(names(sortRows(rows, { key: 'ridden', descending: true }))).toEqual([
			'Chain 9',
			'Chain 10'
		]);
	});
});

describe('searchGroups', () => {
	const group = (label: string, rows: PartRow[]): PartGroup => ({
		key: 'drivetrain',
		label,
		count: '',
		summary: '',
		value: null,
		left: null,
		rows,
		free: [],
		status: 'ok',
		due: 0,
		soon: 0,
		open: false
	});
	const groups = [
		group('Drivetrain', [row('KMC X12')]),
		group('Rear wheel', [row('Race King', { label: 'Tire' }), row('XT', { label: 'Cassette' })])
	];

	it('finds parts by name, type and group, and drops empty groups', () => {
		const found = (query: string) => searchGroups(groups, query).flatMap((g) => names(g.rows));
		expect(found('  ')).toHaveLength(3);
		expect(found('kmc')).toEqual(['KMC X12']);
		expect(found('rear tire')).toEqual(['Race King']);
		expect(searchGroups(groups, 'saddle')).toEqual([]);
	});
});
