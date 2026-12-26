<!--
	Single choice, the selected one is inverse: one track while the options
	fit one line on a phone, else pills that wrap.
-->
<script lang="ts" generics="T extends string | number">
	import type { Component } from 'svelte';
	import { RadioGroup } from 'bits-ui';
	import { choice, choiceTrack } from '#lib/components/ui/choice.js';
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

	// The radio group only knows texts; a value can be a number.
	function choose(chosen: string): void {
		const option = options.find((o) => String(o.value) === chosen);
		if (option !== undefined) {
			value = option.value;
		}
	}
</script>

<RadioGroup.Root
	bind:value={() => String(value), choose}
	orientation="horizontal"
	aria-label={label}
	class={grouped ? cn('grid auto-cols-fr grid-flow-col', choiceTrack) : 'flex flex-wrap gap-2'}
>
	{#each options as option (option.value)}
		{const selected = $derived(option.value === value)}
		<RadioGroup.Item
			value={String(option.value)}
			aria-label={option.ariaLabel}
			disabled={option.disabled}
			class={cn(
				choice(selected),
				'min-w-touch gap-1.5 disabled:pointer-events-none disabled:opacity-45 desktop:min-w-dense',
				!grouped && 'border-0 px-4.5 desktop:border-0 desktop:px-4',
				!grouped && !selected && 'bg-raised'
			)}
		>
			{#if option.icon}
				<option.icon size={20} aria-hidden="true" />
			{:else}
				{option.label}
			{/if}
		</RadioGroup.Item>
	{/each}
</RadioGroup.Root>
