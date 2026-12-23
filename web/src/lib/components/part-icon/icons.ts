import type { components } from '../../api/schema';

type ComponentType = components['schemas']['ComponentType'];

/** Files in design/icons/ that part types use. */
export type PartIconName =
	| 'bearing'
	| 'brake-pads'
	| 'cassette'
	| 'chain'
	| 'fork'
	| 'headset'
	| 'hub'
	| 'rotor'
	| 'shock'
	| 'tire'
	| 'wheel';

export const iconOf: Record<ComponentType, PartIconName | 'bike'> = {
	chain: 'chain',
	cassette: 'cassette',
	tire: 'tire',
	rotor: 'rotor',
	pads: 'brake-pads',
	front_wheel: 'wheel',
	rear_wheel: 'wheel',
	freehub: 'hub',
	bearing: 'bearing',
	bottom_bracket: 'bearing',
	headset: 'headset',
	fork: 'fork',
	rear_shock: 'shock',
	bike: 'bike'
};
