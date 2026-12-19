import type { Anchor, Marker } from '#lib/bike.js';
import type { Point } from './anchors.js';

/** Visible part of the drawings' viewBox (`0 40 360 192`). */
export const view = { x: 0, y: 40, width: 360, height: 192 };

const pillHeight = 24;
/** Above the wheels, below the saddle line. */
const topRow = 62;
/** Below the chainstay, on the ground line. */
const bottomRow = 206;
const margin = 4;
const gap = 6;

/** Rough width of a pill: icon, Inter 12/600 text, padding. */
export function pillWidth(text: string): number {
	return Math.round(27 + text.length * 6.8 + 11);
}

export interface Pill {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface PlacedMarker {
	marker: Marker;
	at: Point & { target?: Point };
	/** Soon and Due get a labelled pill; OK is a small ring at `at`. */
	pill: Pill | null;
}

const prefersTop = new Set<Anchor>(['front_wheel', 'rear_wheel', 'headset']);

function overlaps(a: Pill, b: Pill): boolean {
	return a.y === b.y && a.x < b.x + b.width + gap && b.x < a.x + a.width + gap;
}

/**
 * Places the pills of Soon and Due markers in a row above or below the bike,
 * near their anchor and without overlapping each other. Markers without an
 * anchor on this drawing are dropped (the part tree still lists them).
 */
export function placeMarkers(
	markers: Marker[],
	anchors: Partial<Record<Anchor, Point & { target?: Point }>>
): PlacedMarker[] {
	const placed: PlacedMarker[] = [];
	const pills: Pill[] = [];
	const withAnchor = markers
		.map((marker) => ({ marker, at: anchors[marker.anchor] }))
		.filter((m): m is { marker: Marker; at: Point & { target?: Point } } => m.at !== undefined)
		.sort((a, b) => a.at.x - b.at.x);

	for (const { marker, at } of withAnchor) {
		if (marker.status === 'ok') {
			placed.push({ marker, at, pill: null });
			continue;
		}
		const width = pillWidth(marker.text);
		const x = Math.min(Math.max(at.x - width / 2, margin), view.width - margin - width);
		const rows = prefersTop.has(marker.anchor) ? [topRow, bottomRow] : [bottomRow, topRow];
		let pill: Pill | undefined;
		for (const y of rows) {
			const candidate = { x, y, width, height: pillHeight };
			if (!pills.some((p) => overlaps(p, candidate))) {
				pill = candidate;
				break;
			}
		}
		if (pill === undefined) {
			// Both rows are taken here: move right of the pills in the preferred row.
			const y = rows[0] ?? bottomRow;
			const right = Math.max(...pills.filter((p) => p.y === y).map((p) => p.x + p.width));
			pill = {
				x: Math.min(right + gap, view.width - margin - width),
				y,
				width,
				height: pillHeight
			};
		}
		pills.push(pill);
		placed.push({ marker, at, pill });
	}
	return placed;
}

/** Where the leader from the anchor meets the pill: straight up or down if it can. */
export function leaderEnd(at: Point, pill: Pill): Point {
	const x = Math.min(Math.max(at.x, pill.x + 12), pill.x + pill.width - 12);
	const y = pill.y > at.y ? pill.y : pill.y + pill.height;
	return { x, y };
}
