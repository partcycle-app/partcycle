import type { PartGroup, PartRow } from './rows.js';
import type { Status } from '#lib/service/status.js';

export type SortKey = 'name' | 'bike' | 'type' | 'next' | 'left' | 'ridden' | 'last';

export interface Sort {
	key: SortKey;
	descending: boolean;
}

/** Columns whose large values matter first: a first click sorts them down. */
const largeFirst = new Set<SortKey>(['ridden', 'last']);

/** A header click: sorts by it, then the other way, then back to the groups. */
export function nextSort(sort: Sort | null, key: SortKey): Sort | null {
	const descending = largeFirst.has(key);
	if (sort?.key !== key) {
		return { key, descending };
	}
	return sort.descending === descending ? { key, descending: !descending } : null;
}

const rank: Record<Status, number> = { due: 0, soon: 1, ok: 2 };
const text = new Intl.Collator('en', { numeric: true });

/** What a column sorts by; `null` for a row without a value there. */
const valueOf: Record<SortKey, (row: PartRow) => string | number | null> = {
	name: (row) => row.name,
	bike: (row) => row.bike ?? null,
	type: (row) => row.label,
	next: (row) => row.next,
	// Due before soon before the rest, whatever their share; the most overdue first.
	left: (row) =>
		row.left === null
			? null
			: row.status === 'due'
				? -(row.used ?? 1)
				: rank[row.status] * 2 + row.left,
	ridden: (row) => row.distance,
	last: (row) => row.lastService?.getTime() ?? null
};

/** Sorted by one column; rows without a value there stay at the end. */
export function sortRows(rows: PartRow[], { key, descending }: Sort): PartRow[] {
	return rows.toSorted((a, b) => {
		const [x, y] = [valueOf[key](a), valueOf[key](b)];
		if (x === null || y === null) {
			return Number(x === null) - Number(y === null) || text.compare(a.name, b.name);
		}
		const order =
			typeof x === 'number' && typeof y === 'number' ? x - y : text.compare(String(x), String(y));
		return (descending ? -order : order) || text.compare(a.name, b.name);
	});
}

/** Groups with only the parts that match every word: by name, type, group, bike or next service. */
export function searchGroups<G extends Pick<PartGroup, 'rows'> & { label: string | null }>(
	groups: G[],
	query: string
): G[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);
	if (words.length === 0) {
		return groups;
	}
	return groups.flatMap((group) => {
		const rows = group.rows.filter((row) => {
			const all = [row.name, row.label, group.label, row.bike, row.next].join(' ').toLowerCase();
			return words.every((word) => all.includes(word));
		});
		return rows.length === 0 ? [] : [{ ...group, rows }];
	});
}
