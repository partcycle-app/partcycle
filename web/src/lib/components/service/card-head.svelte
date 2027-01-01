<!--
	Title, value and bar of a card that opens downwards, all one button. Under the
	mouse it is tinted: all of a closed card, only this part once there is more below.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CaretDownIcon, WarningIcon } from 'phosphor-svelte';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import type { Happening } from '#lib/service/service.js';
	import type { Status } from '#lib/service/status.js';
	import type { Scale } from '#lib/service/rule-card.js';
	import { cn } from '#lib/utils.js';
	import RuleScale from './rule-scale.svelte';

	let {
		icon,
		title,
		value,
		status,
		scale,
		filled = false,
		controls,
		open = $bindable(),
		children
	}: {
		icon: Happening;
		title: string;
		/** "180 km left", "0.52 %" */
		value: string;
		status: Status;
		scale: Scale | null;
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
	<span class="flex flex-none items-center gap-1.5 text-small font-semibold whitespace-nowrap">
		{#if filled}
			<WarningIcon size={16} weight="bold" role="img" aria-label="Due" class="flex-none" />
		{/if}
		{value}
	</span>
{/snippet}

{#snippet arrow()}
	<CaretDownIcon
		size={18}
		weight="bold"
		aria-hidden="true"
		class={cn('flex-none transition-transform motion-reduce:transition-none', open && 'rotate-180')}
	/>
{/snippet}

<div class="relative isolate">
	<button
		type="button"
		aria-expanded={open}
		aria-controls={controls}
		onclick={() => (open = !open)}
		class={cn(
			'flex min-h-touch w-full cursor-pointer items-center gap-3 rounded-sm text-left desktop:gap-2.5',
			// Lies behind the text and the bar, and takes their clicks.
			'after:absolute after:-z-10 after:transition-colors',
			filled || open
				? 'after:-inset-x-2 after:-top-1 after:-bottom-1.5 after:rounded-lg'
				: 'after:-inset-x-4 after:-top-2 after:-bottom-3.5',
			filled
				? 'outline-status-due hover:after:bg-status-due/8 desktop:gap-2'
				: 'hover:after:bg-raised/60'
		)}
	>
		<ServiceIcon kind={icon} class="desktop:size-5" />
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

	{#if scale !== null}
		<div class={cn('pointer-events-none', open ? 'mt-3' : 'mt-1.5')}>
			<RuleScale {scale} {status} {filled} icons={open} />
		</div>
	{/if}
</div>
