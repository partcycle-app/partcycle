<!-- Single choice as pill chips; the selected one is inverse. -->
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
		{const selected = $derived(option.value === value)}
		<button
			type="button"
			role="radio"
			aria-checked={selected}
			aria-label={option.ariaLabel}
			disabled={option.disabled}
			onclick={() => (value = option.value)}
			class={cn(
				'inline-flex min-h-touch min-w-touch items-center justify-center gap-1.5 rounded-full bg-raised px-4.5 font-medium disabled:pointer-events-none disabled:opacity-45 desktop:min-h-dense desktop:min-w-dense desktop:px-4 desktop:text-small',
				selected ? 'bg-foreground font-semibold text-background' : 'hover:bg-selected'
			)}
		>
			{#if option.icon}
				<option.icon size={20} aria-hidden="true" />
			{:else}
				{option.label}
			{/if}
		</button>
	{/each}
</div>
