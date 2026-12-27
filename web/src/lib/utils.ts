import { clsx, type ClassValue } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';

// Our font sizes (layout.css `--text-*`), so tailwind-merge sees `text-small`
// as a size and keeps it next to a colour such as `text-primary-foreground`.
const twMerge = extendTailwindMerge({
	extend: {
		theme: {
			text: [
				'label',
				'caption',
				'small',
				'body',
				'lead',
				'card-title',
				'title',
				'figure',
				'heading'
			]
		}
	}
});

/** Joins class names and lets later Tailwind classes win over earlier ones. */
export function cn(...inputs: ClassValue[]): string {
	return twMerge(clsx(inputs));
}

/** What makes a link do something in place, see `inPlace`. */
export interface InPlace {
	onclick?: (event: MouseEvent) => void;
	'data-sveltekit-preload-data'?: false;
}

/**
 * Attributes for a link that does something in place; without `run` it stays a
 * plain link. Ctrl, Cmd, Shift and middle clicks still open it in a new tab.
 * Its page is not loaded ahead, as a click never goes there.
 */
export function inPlace(run: (() => void) | undefined): InPlace {
	if (run === undefined) {
		return {};
	}
	return {
		onclick: (event) => {
			if (!event.metaKey && !event.ctrlKey && !event.shiftKey) {
				event.preventDefault();
				run();
			}
		},
		'data-sveltekit-preload-data': false
	};
}

// Prop helpers used by the shadcn-svelte components in components/ui.
/* eslint-disable @typescript-eslint/no-explicit-any -- generic helpers as shipped by shadcn-svelte */
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, 'child'> : T;
export type WithoutChildren<T> = T extends { children?: any } ? Omit<T, 'children'> : T;
/* eslint-enable @typescript-eslint/no-explicit-any */
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>;
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & { ref?: U | null };
