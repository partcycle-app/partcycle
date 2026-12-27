import type { components } from '#lib/api/schema.js';

type ComponentType = components['schemas']['ComponentType'];

/** Files in design/icons/ that part types use. */
export type PartIconName =
	| 'bearing'
	| 'brake'
	| 'brake-pads'
	| 'cassette'
	| 'chain'
	| 'cockpit'
	| 'fork'
	| 'headset'
	| 'hub'
	| 'rotor'
	| 'shock'
	| 'tire'
	| 'wheel';

/** Groups of parts that no single part stands for. */
export type IconFor = ComponentType | 'cockpit';

export const iconOf: Record<IconFor, PartIconName | 'bike'> = {
	chain: 'chain',
	cassette: 'cassette',
	tire: 'tire',
	rotor: 'rotor',
	pads: 'brake-pads',
	brake: 'brake',
	front_wheel: 'wheel',
	rear_wheel: 'wheel',
	freehub: 'hub',
	bearing: 'bearing',
	bottom_bracket: 'bearing',
	headset: 'headset',
	fork: 'fork',
	rear_shock: 'shock',
	bike: 'bike',
	cockpit: 'cockpit'
};
