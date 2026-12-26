<!-- Two or three exclusive options side by side (Stock / Retired). -->
<script lang="ts" generics="T extends string">
	import type { Component } from 'svelte';
	import { choice, choiceTrack } from '#lib/components/ui/choice.js';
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

<div
	role="radiogroup"
	aria-label={label}
	class={cn('grid auto-cols-fr grid-flow-col', choiceTrack)}
>
	{#each options as option (option.value)}
		{const selected = $derived(option.value === value)}
		<button
			type="button"
			role="radio"
			aria-checked={selected}
			onclick={() => (value = option.value)}
			class={cn(choice(selected), 'gap-2 px-3')}
		>
			{#if option.icon}
				<option.icon size={20} aria-hidden="true" />
			{/if}
			{option.label}
		</button>
	{/each}
</div>
