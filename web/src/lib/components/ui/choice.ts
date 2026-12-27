import { cn } from '#lib/utils.js';

/**
 * A row of exclusive choices: one round track, the selected choice is an
 * inverse pill inside it. Add the layout of the row (grid or flex).
 */
export const choiceTrack = 'rounded-full bg-raised';

/**
 * One choice on the track. The transparent border keeps the pill off the edge
 * while the whole height of the track takes the tap.
 */
export function choice(selected: boolean): string {
	return cn(
		'inline-flex min-h-touch items-center justify-center rounded-full border-4 border-transparent bg-clip-padding font-medium desktop:min-h-dense desktop:border-3 desktop:text-small',
		selected ? 'bg-foreground font-semibold text-background' : 'hover:bg-selected'
	);
}
