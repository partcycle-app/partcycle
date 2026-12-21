import type { components } from '#lib/api/schema.js';
import type { Anchor } from '#lib/bike.js';

/** Side views the bike page can draw: one per bike type. */
export type BikeDrawing = components['schemas']['BikeType'];

export interface Point {
	x: number;
	y: number;
}

/**
 * Where a marker sits on each drawing, in the drawings' viewBox
 * (0 40 360 192). Parts hidden behind others (bottom bracket, pads) sit
 * beside them with a dotted leader to `target`. Taken from the anchors board
 * of the hi-fi canvas. Suspension anchors exist only where the drawing shows
 * the part: the fork on hardtail and full suspension, the rear shock on full
 * suspension (road and gravel forks are rigid and get no marker).
 */
type Anchors = Record<CommonAnchor, AnchorPoint> & Partial<Record<Anchor, AnchorPoint>>;
type CommonAnchor = Exclude<Anchor, 'fork' | 'rear_shock'>;
type AnchorPoint = Point & { target?: Point };

export const anchors: Record<BikeDrawing, Anchors> = {
	road: {
		chain: { x: 123, y: 195 },
		bottom_bracket: { x: 136, y: 208.5, target: { x: 164, y: 178 } },
		headset: { x: 240.5, y: 93 },
		pads_front: { x: 252, y: 143, target: { x: 258, y: 158.5 } },
		pads_rear: { x: 108, y: 141, target: { x: 96, y: 159 } },
		front_wheel: { x: 300, y: 166 },
		rear_wheel: { x: 54, y: 165 }
	},
	gravel: {
		chain: { x: 119, y: 195 },
		bottom_bracket: { x: 167, y: 209, target: { x: 160, y: 177 } },
		headset: { x: 235.5, y: 82 },
		pads_front: { x: 255, y: 138, target: { x: 263, y: 155.5 } },
		pads_rear: { x: 104, y: 141, target: { x: 92, y: 159 } },
		front_wheel: { x: 305, y: 163 },
		rear_wheel: { x: 50, y: 163 }
	},
	hardtail: {
		chain: { x: 111, y: 192 },
		bottom_bracket: { x: 158.5, y: 201, target: { x: 151.5, y: 170 } },
		headset: { x: 243, y: 77 },
		pads_front: { x: 260, y: 135, target: { x: 269, y: 152.5 } },
		pads_rear: { x: 100, y: 138, target: { x: 87, y: 157 } },
		front_wheel: { x: 311, y: 161 },
		rear_wheel: { x: 45, y: 161 },
		fork: { x: 243, y: 111, target: { x: 257.2, y: 109.2 } }
	},
	full_suspension: {
		chain: { x: 111, y: 192 },
		bottom_bracket: { x: 159.5, y: 200, target: { x: 152.5, y: 169 } },
		headset: { x: 240, y: 78 },
		pads_front: { x: 262.5, y: 135, target: { x: 271.5, y: 152.5 } },
		pads_rear: { x: 99, y: 138, target: { x: 86, y: 157 } },
		front_wheel: { x: 313.5, y: 161 },
		rear_wheel: { x: 44, y: 161 },
		fork: { x: 243, y: 114, target: { x: 257.2, y: 110.6 } },
		rear_shock: { x: 171.1, y: 111.8 }
	}
};
