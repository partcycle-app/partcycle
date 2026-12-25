<!--
	Single choice, the selected one is inverse: a button group while the options
	fit one line on a phone, else pills that wrap.
-->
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

	const grouped = $derived(
		options.length <= 4 && options.every((option) => option.label.length <= 9)
	);
</script>

<div
	role="radiogroup"
	aria-label={label}
	class={grouped ? 'grid auto-cols-fr grid-flow-col gap-segment' : 'flex flex-wrap gap-2'}
>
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
				'inline-flex min-h-touch min-w-touch items-center justify-center gap-1.5 bg-raised font-medium disabled:pointer-events-none disabled:opacity-45 desktop:min-h-dense desktop:min-w-dense desktop:text-small',
				grouped
					? 'rounded-sm px-1 first:rounded-l-full last:rounded-r-full'
					: 'rounded-full px-4.5 desktop:px-4',
				selected ? 'rounded-full bg-foreground font-semibold text-background' : 'hover:bg-selected'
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
