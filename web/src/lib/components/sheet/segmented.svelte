<!-- Two or three exclusive options side by side (Stock / Retired). -->
<script lang="ts" generics="T extends string">
	import type { Component } from 'svelte';
	import { cn } from '#lib/utils.js';

	let {
		options,
		value = $bindable(),
		label
	}: {
		options: {
			value: T;
			label: string;
			icon?: Component<{ size?: number; 'aria-hidden'?: 'true' }>;
		}[];
		value: T;
		label: string;
	} = $props();
</script>

<div role="radiogroup" aria-label={label} class="grid auto-cols-fr grid-flow-col gap-segment">
	{#each options as option (option.value)}
		{const selected = $derived(option.value === value)}
		<button
			type="button"
			role="radio"
			aria-checked={selected}
			onclick={() => (value = option.value)}
			class={cn(
				'inline-flex min-h-touch items-center justify-center gap-2 rounded-sm bg-raised px-3 font-medium first:rounded-l-full last:rounded-r-full desktop:min-h-dense desktop:text-small',
				selected ? 'rounded-full bg-foreground font-semibold text-background' : 'hover:bg-selected'
			)}
		>
			{#if option.icon}
				<option.icon size={20} aria-hidden="true" />
			{/if}
			{option.label}
		</button>
	{/each}
</div>
