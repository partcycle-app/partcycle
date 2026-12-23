<script lang="ts" module>
	import { type VariantProps, tv } from 'tailwind-variants';
	import { cn, type WithElementRef } from '#lib/utils.js';
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements';

	export const buttonVariants = tv({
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
	});

	export type ButtonVariant = VariantProps<typeof buttonVariants>['variant'];
	export type ButtonSize = VariantProps<typeof buttonVariants>['size'];

	export type ButtonProps = WithElementRef<HTMLButtonAttributes> &
		WithElementRef<HTMLAnchorAttributes> & {
			variant?: ButtonVariant;
			size?: ButtonSize;
			/**
			 * Its action is running: the button keeps its label and its focus but
			 * takes no clicks. After a moment a ring replaces the icon.
			 */
			loading?: boolean;
		};
</script>

<script lang="ts">
	import { delayed, Ring } from '#lib/components/loading/index.js';

	let {
		class: className,
		variant = 'default',
		size = 'default',
		ref = $bindable(null),
		href,
		type = 'button',
		disabled,
		loading = false,
		onclick,
		children,
		...restProps
	}: ButtonProps = $props();

	const ring = delayed(() => loading);

	// Also stops Enter in a text field, which clicks the submit button.
	function block(event: MouseEvent): void {
		event.preventDefault();
		event.stopPropagation();
	}
</script>

{#if href}
	<a
		href={disabled ? undefined : href}
		bind:this={ref}
		data-slot="button"
		class={cn(buttonVariants({ variant, size }), disabled && 'opacity-50', className)}
		aria-disabled={disabled}
		role={disabled ? 'link' : undefined}
		tabindex={disabled ? -1 : undefined}
		{onclick}
		{...restProps}
	>
		{@render children?.()}
	</a>
{:else}
	<button
		bind:this={ref}
		data-slot="button"
		class={cn(
			buttonVariants({ variant, size }),
			ring.current && '[&>svg:not([data-ring])]:hidden',
			className
		)}
		{type}
		{disabled}
		aria-busy={loading || undefined}
		aria-disabled={loading || undefined}
		onclick={loading ? block : onclick}
		{...restProps}
	>
		{#if ring.current}<Ring />{/if}
		{@render children?.()}
	</button>
{/if}
