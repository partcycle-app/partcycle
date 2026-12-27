import type { components } from '#lib/api/schema.js';

type ComponentType = components['schemas']['ComponentType'];

/** Groups of the part tree, in their default order (docs/design-system.md). */
export const groupOrder = [
	'drivetrain',
	'rear_wheel',
	'front_wheel',
	'brakes',
	'suspension',
	'cockpit',
	'frame'
] as const;

export type GroupKey = (typeof groupOrder)[number];

export const groupLabels: Record<GroupKey, string> = {
	drivetrain: 'Drivetrain',
	rear_wheel: 'Rear wheel',
	front_wheel: 'Front wheel',
	brakes: 'Brakes',
	suspension: 'Suspension',
	cockpit: 'Cockpit',
	frame: 'Frame'
};

/**
 * Slots that decide the group of the part in them, wherever they are: the
 * cassette sits on the rear wheel. Parts in other slots go with the part they
 * are mounted on.
 */
export const groupBySlot: Record<string, GroupKey> = {
	chain: 'drivetrain',
	cassette: 'drivetrain',
	bottom_bracket: 'drivetrain',
	rear_wheel: 'rear_wheel',
	front_wheel: 'front_wheel',
	brake_front: 'brakes',
	brake_rear: 'brakes',
	pads_front: 'brakes',
	pads_rear: 'brakes',
	headset: 'cockpit',
	fork: 'suspension',
	rear_shock: 'suspension'
};

const typeLabels: Record<ComponentType, string> = {
	chain: 'Chain',
	cassette: 'Cassette',
	tire: 'Tire',
	rotor: 'Rotor',
	pads: 'Brake pads',
	brake: 'Brake',
	front_wheel: 'Front wheel',
	rear_wheel: 'Rear wheel',
	freehub: 'Freehub',
	bearing: 'Bearing',
	bottom_bracket: 'Bottom bracket',
	headset: 'Headset',
	fork: 'Fork',
	rear_shock: 'Rear shock',
	bike: 'Frame'
};

/** "Chain", "Bottom bracket". */
export function typeLabel(type: ComponentType): string {
	return typeLabels[type];
}

const slotSuffixes: Record<string, string> = {
	bearing_left: 'left',
	bearing_right: 'right',
	brake_front: 'front',
	brake_rear: 'rear',
	pads_front: 'front',
	pads_rear: 'rear'
};

/** "left", "front" for slots a part type has twice, else `null`. */
export function slotSuffix(slot: string): string | null {
	return slotSuffixes[slot] ?? null;
}

/** Type label with the side where a part type sits twice: "Bearing, left". */
export function partLabel(type: ComponentType, slot: string | null): string {
	const suffix = slot === null ? undefined : slotSuffixes[slot];
	return suffix === undefined ? typeLabel(type) : `${typeLabel(type)}, ${suffix}`;
}
