import type { components } from '#lib/api/schema.js';

export type BikeType = components['schemas']['BikeType'];

const labels: Record<BikeType, string> = {
	road: 'Road',
	gravel: 'Gravel',
	hardtail: 'Hardtail',
	full_suspension: 'Full suspension'
};

/** Every bike type with its name, in the order the user chooses from. */
export const bikeTypes = (Object.keys(labels) as BikeType[]).map((type) => ({
	type,
	label: labels[type]
}));
