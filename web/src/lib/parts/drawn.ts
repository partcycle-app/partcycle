import type { components } from '#lib/api/schema.js';
import type { Status } from '#lib/service/status.js';

type ComponentType = components['schemas']['ComponentType'];

/** Parts the drawing can show, see components/parts/drawing/shapes.ts. */
export type DrawnPart =
	| 'chain'
	| 'cassette'
	| 'bottom_bracket'
	| 'headset'
	| 'fork'
	| 'rear_shock'
	| 'pads_front'
	| 'pads_rear'
	| `${'front' | 'rear'}_${'tire' | 'wheel' | 'rotor' | 'hub'}`;

/** A part and where the drawing shows it. */
export interface PartOnBike {
	id: string;
	drawn: DrawnPart;
	status: Status;
}

export type WheelSide = 'front' | 'rear';

/**
 * Where the drawing shows a part, `null` for what it leaves out. `side` is the
 * wheel the part hangs on.
 */
export function drawnAs(
	type: ComponentType,
	slot: string | null,
	side: WheelSide | null
): DrawnPart | null {
	switch (type) {
		case 'chain':
		case 'cassette':
		case 'bottom_bracket':
		case 'headset':
		case 'fork':
		case 'rear_shock':
		case 'front_wheel':
		case 'rear_wheel':
			return type;
		case 'pads':
			return slot === 'pads_front' ? 'pads_front' : 'pads_rear';
		case 'brake':
			// The caliper is where its pads are.
			return slot === 'brake_front' ? 'pads_front' : 'pads_rear';
		case 'tire':
		case 'rotor':
			return `${side ?? 'rear'}_${type}`;
		case 'freehub':
			return 'rear_hub';
		case 'bearing':
			// Only the bearings in a hub; others have no place of their own.
			return side === null ? null : `${side}_hub`;
		case 'bike':
			return null;
	}
}
