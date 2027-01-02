import type { components } from '#lib/api/schema.js';
import { typeLabel } from './labels.js';
import { findKind } from './mounting.js';

type CatalogBuild = components['schemas']['CatalogBuild'];
type Component = components['schemas']['Component'];

/** Brand and model as one text, as they are typed; empty without them. */
export function makeOf({ brand, model }: Pick<Component, 'brand' | 'model'>): string {
	return [brand, model].filter(Boolean).join(' ');
}

/**
 * The names a part has when nobody gave it one: "Suspension fork", "Fork", and
 * "Front tire" from the setup of a bike. The first is for a part that had
 * another name before.
 */
export function genericNames(
	{ type, subtype }: Pick<Component, 'type' | 'subtype'>,
	builds: Pick<CatalogBuild, 'parts'>[]
): string[] {
	const label = typeLabel(type);
	const ofBuilds = builds
		.flatMap((build) => build.parts)
		.filter((part) => part.type === type)
		.map((part) => part.name);
	return [...new Set([findKind(type, subtype)?.label ?? label, label, ...ofBuilds])];
}

/** The name the user gave a part; empty for its brand and model or a generic name. */
export function givenName(
	part: Pick<Component, 'name' | 'brand' | 'model'>,
	generic: string[]
): string {
	return part.name === makeOf(part) || generic.includes(part.name) ? '' : part.name;
}

/** What a part is called without a name of its own: brand and model, else what it is. */
export function usualName(make: string, before: string, generic: string[]): string {
	const typed = make.trim();
	if (typed !== '') {
		return typed;
	}
	// "Front tire" says more than "Tire".
	return generic.includes(before) ? before : (generic[0] ?? before);
}
