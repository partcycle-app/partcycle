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

<div
	role="radiogroup"
	aria-label={label}
	class="grid auto-cols-fr grid-flow-col gap-1 rounded-lg border p-1"
>
	{#each options as option (option.value)}
		{@const selected = option.value === value}
		<button
			type="button"
			role="radio"
			aria-checked={selected}
			onclick={() => (value = option.value)}
			class={cn(
				'inline-flex min-h-10 items-center justify-center gap-2 rounded-md font-semibold text-muted-foreground hover:text-foreground',
				selected && 'bg-primary text-primary-foreground hover:text-primary-foreground'
			)}
		>
			{#if option.icon}
				<option.icon size={18} aria-hidden="true" />
			{/if}
			{option.label}
		</button>
	{/each}
</div>
