<!-- Single choice as pill chips; the selected one is filled amber. -->
<script lang="ts" generics="T extends string | number">
	import type { Component } from 'svelte';
	import { cn } from '#lib/utils.js';

	let {
		options,
		value = $bindable(),
		label
	}: {
		/** An option with an icon shows the icon alone and needs `ariaLabel`. */
		options: {
			value: T;
			label: string;
			disabled?: boolean;
			ariaLabel?: string;
			icon?: Component<{ size?: number; 'aria-hidden'?: 'true' }>;
		}[];
		value: T;
		/** Accessible name of the group. */
		label: string;
	} = $props();
</script>

<div role="radiogroup" aria-label={label} class="flex flex-wrap gap-2">
	{#each options as option (option.value)}
		{@const selected = option.value === value}
		<button
			type="button"
			role="radio"
			aria-checked={selected}
			aria-label={option.ariaLabel}
			disabled={option.disabled}
			onclick={() => (value = option.value)}
			class={cn(
				'inline-flex min-h-10 min-w-10 items-center justify-center gap-1.5 rounded-full border border-border-strong px-3.5 text-small font-semibold hover:bg-accent disabled:pointer-events-none disabled:opacity-45',
				selected && 'border-primary bg-primary text-primary-foreground hover:bg-primary/90'
			)}
		>
			{#if option.icon}
				<option.icon size={18} aria-hidden="true" />
			{:else}
				{option.label}
			{/if}
		</button>
	{/each}
</div>
