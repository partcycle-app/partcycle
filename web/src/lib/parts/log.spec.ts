import { describe, expect, it } from 'vitest';
import type { components } from '#lib/api/schema.js';
import { logFigures, logLine, searchLog } from './log.js';

type LogEntry = components['schemas']['LogEntry'];

const now = new Date('2026-12-24T12:00:00');
const bike = { id: 'bike', type: 'bike' as const, name: 'Gravel' };
const chain = { id: 'c', type: 'chain' as const, name: 'Chain A' };

const products = new Map([['silca', 'Silca Secret Chain Blend']]);

function waxed(
	id: string,
	at: string,
	notes: string | null = null,
	product_id: string | null = null
): LogEntry {
	return {
		kind: 'service',
		id,
		at,
		bike,
		component: chain,
		service: {
			id,
			component_id: chain.id,
			kind: 'wax',
			condition_before: null,
			wet_before: false,
			performed_at: at,
			created_at: at,
			notes,
			product_id,
			measurements: []
		}
	};
}

function mounted(id: string, at: string): LogEntry {
	return { kind: 'mounted', id, at, bike, component: chain, parent: bike, slot: 'chain' };
}

const entries = [
	waxed('s2', '2026-12-01T09:00:00Z', 'Hot wax'),
	waxed('s1', '2026-06-01T09:00:00Z', null, 'silca'),
	mounted('m1', '2026-05-01T09:00:00Z')
];
const lines = entries.map((entry) => logLine(entry, bike.id, products, now));

describe('logLine', () => {
	it('carries the note and points into the history of the part', () => {
		expect(lines[0]).toMatchObject({
			kind: 'service',
			type: 'Chain',
			note: 'Hot wax',
			historyId: 'service-s2'
		});
		expect(lines[2]).toMatchObject({ kind: 'parts', note: null, historyId: 'mount-m1' });
	});
});

describe('searchLog', () => {
	it('filters by kind', () => {
		expect(searchLog(lines, 'parts', '').map((l) => l.recordId)).toEqual(['m1']);
		expect(searchLog(lines, 'measurement', '')).toEqual([]);
	});

	it('finds the wax that was used', () => {
		expect(searchLog(lines, 'all', 'silca').map((l) => l.recordId)).toEqual(['s1']);
	});

	it('finds every word, also in the note', () => {
		expect(searchLog(lines, 'all', 'chain HOT').map((l) => l.recordId)).toEqual(['s2']);
		expect(searchLog(lines, 'all', 'chain tire')).toEqual([]);
	});
});

describe('logFigures', () => {
	it('names the latest of each kind', () => {
		expect(logFigures(lines, true, now).map((f) => f.value)).toEqual([
			'Dec 1, Chain A',
			'None yet',
			'May 1, Chain A',
			'2 services'
		]);
	});

	it('does not claim more than it has loaded', () => {
		expect(logFigures(lines, false, now).map((f) => f.value)).toEqual([
			'Dec 1, Chain A',
			'Before May 1',
			'May 1, Chain A',
			'2+ services'
		]);
	});
});
