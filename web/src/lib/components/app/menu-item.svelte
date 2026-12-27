<!-- One entry of the sidebar: an icon or a bike. Closed, its name is a tooltip. -->
<script lang="ts">
	import type { Component, ComponentProps } from 'svelte';
	import { Tooltip } from 'bits-ui';
	import { ClockIcon, WarningIcon, type HouseIcon } from 'phosphor-svelte';
	import type { BikeSummary } from '#lib/bikes/garage.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import { initials } from '#lib/bikes/menu.js';
	import { cn } from '#lib/utils.js';

	let {
		href,
		label,
		note = '',
		icon: Icon,
		bike,
		count = null,
		current,
		open
	}: {
		href: string;
		label: string;
		/** What the counts say, for the tooltip and screen readers. */
		note?: string;
		icon?: Component<ComponentProps<typeof HouseIcon>>;
		/** Instead of an icon: initials when closed, the name alone when open. */
		bike?: BikeSummary;
		count?: string | null;
		current: boolean;
		open: boolean;
	} = $props();
</script>

<Tooltip.Root disabled={open}>
	<Tooltip.Trigger>
		{#snippet child({ props })}
			<a
				{...props}
				{href}
				aria-label={note === '' ? label : `${label}, ${note}`}
				aria-current={current ? 'page' : undefined}
				class={cn(
					'relative flex h-10 flex-none items-center gap-3 rounded-full pr-3 pl-3.5 text-small hover:bg-raised',
					!open && 'pr-0',
					!open && bike !== undefined && 'pl-2.5',
					current && 'bg-selected font-semibold hover:bg-selected'
				)}
			>
				{#if Icon !== undefined}
					<span class="relative flex flex-none">
						<Icon size={20} weight={current ? 'fill' : 'regular'} aria-hidden="true" />
						{#if !open && count !== null}
							<span
								class="absolute -top-2 left-2.5 min-w-4.5 rounded-full bg-foreground px-1 text-center text-label leading-4.5 font-semibold text-background"
							>
								{count}
							</span>
						{/if}
					</span>
				{:else if bike !== undefined && !open}
					<span class="relative flex-none">
						<span
							class={cn(
								'flex size-7 items-center justify-center rounded-sm bg-raised text-label font-semibold',
								current && 'bg-transparent'
							)}
						>
							{initials(bike.name)}
						</span>
						{#if bike.status !== 'ok'}
							<span
								class={cn(
									'absolute -top-1.5 -right-2 flex size-4 items-center justify-center rounded-full',
									bike.status === 'due'
										? 'bg-status-due-bg text-status-due'
										: 'bg-panel text-status-soon'
								)}
							>
								{#if bike.status === 'due'}
									<WarningIcon size={10} weight="bold" aria-hidden="true" />
								{:else}
									<ClockIcon size={14} weight="bold" aria-hidden="true" />
								{/if}
							</span>
						{/if}
					</span>
				{/if}
				{#if open}
					<span class="min-w-0 flex-1 animate-in truncate duration-200 fade-in">{label}</span>
					{#if bike !== undefined}
						<!-- The most urgent count; the label names both. -->
						<StatusChip
							status={bike.status}
							label={bike.status === 'due'
								? `${String(bike.due)} due`
								: `${String(bike.soon)} soon`}
							class="text-label"
						/>
					{/if}
					{#if count !== null}
						<span
							class="min-w-4.5 rounded-full bg-foreground px-1.25 text-center text-label leading-4.5 font-semibold text-background"
						>
							{count}
						</span>
					{/if}
				{/if}
			</a>
		{/snippet}
	</Tooltip.Trigger>
	<Tooltip.Portal>
		<Tooltip.Content
			side="right"
			sideOffset={8}
			class="z-50 rounded-sm bg-foreground px-2.5 py-1 text-small font-medium text-background"
		>
			{note === '' ? label : `${label}, ${note}`}
		</Tooltip.Content>
	</Tooltip.Portal>
</Tooltip.Root>
