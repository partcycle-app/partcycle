import { tv, type VariantProps } from 'tailwind-variants';

export const buttonVariants = tv(
	{
		base: "group/button inline-flex shrink-0 items-center justify-center rounded-full text-body whitespace-nowrap transition-colors select-none disabled:pointer-events-none disabled:opacity-50 aria-disabled:cursor-default [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-5",
		variants: {
			variant: {
				/** The one main action of a screen. */
				default: 'bg-primary font-semibold text-primary-foreground hover:bg-primary/85',
				/** Everything else. */
				tonal: 'bg-raised font-medium text-foreground hover:bg-selected aria-expanded:bg-selected',
				/** On a due card. */
				due: 'bg-status-due font-semibold text-status-due-action hover:bg-status-due/85',
				ghost: 'font-medium hover:bg-raised aria-expanded:bg-raised'
			},
			// 48 px for fingers, 36 px where a mouse points (`desktop:`). `lg` is the
			// main action below a form; it keeps its 56 px next to the text fields.
			size: {
				default: 'h-touch gap-2 px-5.5 desktop:h-dense desktop:px-4 desktop:text-small',
				lg: 'h-action gap-2 px-7 text-lead',
				icon: 'size-touch desktop:size-dense desktop:rounded-md'
			}
		},
		defaultVariants: {
			variant: 'default',
			size: 'default'
		}
	},
	{
		// cn() merges below: it knows our font sizes. The built-in merge takes
		// `text-lead` for a colour and drops the label colour.
		twMerge: false
	}
);

export type ButtonVariant = VariantProps<typeof buttonVariants>['variant'];
export type ButtonSize = VariantProps<typeof buttonVariants>['size'];
