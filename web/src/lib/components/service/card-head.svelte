<!-- Title and value of a card that opens downwards, all one button. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CaretDownIcon, WarningIcon } from 'phosphor-svelte';
	import { StatusChip } from '#lib/components/status/index.js';
	import type { Status } from '#lib/service/status.js';
	import { cn } from '#lib/utils.js';

	let {
		title,
		value,
		status,
		filled = false,
		controls,
		open = $bindable(),
		children
	}: {
		title: string;
		/** "180 km left", "0.52 %" */
		value: string;
		status: Status;
		/** On an amber card. */
		filled?: boolean;
		/** Id of what opens. */
		controls: string;
		open: boolean;
		/** The line below the title. */
		children: Snippet;
	} = $props();
</script>

{#snippet left()}
	<span class="flex-none text-small font-semibold whitespace-nowrap">{value}</span>
{/snippet}

{#snippet arrow()}
	<CaretDownIcon
		size={18}
		weight="bold"
		aria-hidden="true"
		class={cn('flex-none transition-transform motion-reduce:transition-none', open && 'rotate-180')}
	/>
{/snippet}

<button
	type="button"
	aria-expanded={open}
	aria-controls={controls}
	onclick={() => (open = !open)}
	class={cn(
		'flex min-h-touch w-full items-center gap-3 rounded-sm text-left',
		filled && 'outline-status-due desktop:gap-2'
	)}
>
	{#if filled}
		<WarningIcon size={24} weight="bold" role="img" aria-label="Due" class="flex-none" />
	{/if}
	{#if filled}
		<!-- The value and the arrow would leave the title too little room beside it. -->
		<span class="min-w-0 flex-1">
			<span class="flex items-center gap-3">
				<span
					class="line-clamp-2 min-w-0 flex-1 text-lead leading-tight font-semibold wrap-anywhere desktop:text-body"
				>
					{title}
				</span>
				{@render arrow()}
			</span>
			<span class="mt-0.5 flex flex-wrap items-baseline justify-between gap-x-2">
				{@render children()}
				{@render left()}
			</span>
		</span>
	{:else}
		<span class="min-w-0 flex-1">
			<span class="block font-medium">{title}</span>
			{@render children()}
		</span>
		{#if status === 'ok'}
			{@render left()}
		{:else}
			<StatusChip {status} label={value} />
		{/if}
		{@render arrow()}
	{/if}
</button>
