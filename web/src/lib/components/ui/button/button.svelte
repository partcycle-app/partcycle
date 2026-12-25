<script lang="ts" module>
	import { cn, type WithElementRef } from '#lib/utils.js';
	import { buttonVariants, type ButtonSize, type ButtonVariant } from './variants.js';
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements';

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
