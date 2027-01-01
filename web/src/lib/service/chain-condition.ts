import type { components } from '#lib/api/schema.js';
import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
import type { Done } from '#lib/shared/undo.js';
import type { Waxing } from './products.js';

export type ChainCondition = components['schemas']['ChainCondition'];

/** The answers, and what each says about when it was waxed. */
export const conditions: { value: ChainCondition; label: string; note: string }[] = [
	{ value: 'still_smooth', label: 'Still smooth', note: 'Could have gone longer' },
	{ value: 'getting_dry', label: 'Getting dry', note: 'Just in time' },
	{ value: 'noisy', label: 'Noisy', note: 'Too late' }
];

export const askTitle = 'Wax logged';
export const askText = 'How was the chain before?';

/** What is asked once a waxing is saved. The answer is about the one before. */
export interface ChainQuestion {
	/** The waxing just logged, which keeps the answer. */
	serviceId: string;
	waxed: Waxing;
	/** Metres ridden since then; `null` if not known. */
	distance: number | null;
	/** The user tapped "Sounds dry" in between. */
	noted: { at: Date; distance: number } | null;
}

/** What the service form hands back. */
export interface Logged extends Done {
	/** Asked before the form closes; the service is saved already. */
	question?: ChainQuestion | undefined;
}

/** "After 490 km on", "Silca Secret Chain Blend", "": the name stands out. */
export function waxedText(
	{ waxed, distance }: Pick<ChainQuestion, 'waxed' | 'distance'>,
	units: UnitSystem,
	now: Date
): { lead: string; name: string; end: string } {
	const { name } = waxed;
	if (distance !== null) {
		const after = `After ${formatDistance(distance, units)} on`;
		return name === null
			? { lead: `${after} the last wax`, name: '', end: '' }
			: { lead: after, name, end: '' };
	}
	const since = `since ${formatShortDate(waxed.at, now)}`;
	return name === null
		? { lead: `On the last wax, ${since}`, name: '', end: '' }
		: { lead: 'On', name, end: `, ${since}` };
}

/** "getting dry, wet"; `null` if nothing was said. */
export function beforeText(condition: ChainCondition | null, wet: boolean): string | null {
	const label = conditions.find(({ value }) => value === condition)?.label.toLowerCase();
	return [label, wet ? 'wet' : undefined].filter(Boolean).join(', ') || null;
}
