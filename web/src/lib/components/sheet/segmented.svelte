<!-- Two or three exclusive options side by side (Stock / Retired). -->
<script lang="ts" generics="T extends string">
	import type { Component } from 'svelte';
	import { RadioGroup } from 'bits-ui';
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

	function choose(chosen: string): void {
		const option = options.find((o) => o.value === chosen);
		if (option !== undefined) {
			value = option.value;
		}
	}
</script>

<RadioGroup.Root
	bind:value={() => value, choose}
	orientation="horizontal"
	aria-label={label}
	class={cn('grid auto-cols-fr grid-flow-col', choiceTrack)}
>
	{#each options as option (option.value)}
		<RadioGroup.Item value={option.value} class={cn(choice(option.value === value), 'gap-2 px-3')}>
			{#if option.icon}
				<option.icon size={20} aria-hidden="true" />
			{/if}
			{option.label}
		</RadioGroup.Item>
	{/each}
</RadioGroup.Root>
