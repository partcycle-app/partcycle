<!-- One entry of the sidebar: an icon or a bike. Closed, its name is a tooltip. -->
<script lang="ts">
	import type { Component, ComponentProps } from 'svelte';
	import { Tooltip } from 'bits-ui';
	import { ClockIcon, WarningIcon, type HouseIcon } from 'phosphor-svelte';
	import type { BikeSummary } from '#lib/garage.js';
	import { initials } from '#lib/menu.js';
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

	const due = 'border-status-due-border bg-status-due-bg text-status-due';
	const soon = 'border-dashed border-status-soon-border bg-status-soon-bg text-status-soon';
	const chip =
		'inline-flex items-center gap-0.5 rounded-full border-[1.5px] py-px pr-1.5 pl-1 text-label font-semibold tabular-nums';
	const corner = 'flex size-[18px] items-center justify-center rounded-full border-[1.5px]';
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
					'relative flex h-10 flex-none items-center gap-3 rounded-lg pr-2.5 pl-2 font-medium text-muted-foreground hover:bg-accent hover:text-foreground',
					open && bike !== undefined && 'pl-4',
					current && 'bg-selected font-semibold text-foreground'
				)}
			>
				{#if current}
					<span aria-hidden="true" class="absolute inset-y-2 left-0 w-[3px] rounded-full bg-brand"
					></span>
				{/if}
				{#if Icon !== undefined}
					<span class="relative flex w-7 flex-none justify-center">
						<Icon size={20} weight={current ? 'fill' : 'regular'} aria-hidden="true" />
						{#if !open && count !== null}
							<span
								class="absolute -top-2 -right-2.5 min-w-4 rounded-full bg-track px-1 text-center text-[11px] leading-4 font-semibold text-foreground tabular-nums ring-2 ring-background"
							>
								{count}
							</span>
						{/if}
					</span>
				{:else if bike !== undefined && !open}
					<span class="relative flex-none">
						<span
							class={cn(
								'flex size-7 items-center justify-center rounded-md border text-label font-semibold',
								current && 'border-border-strong'
							)}
						>
							{initials(bike.name)}
						</span>
						{#if bike.status !== 'ok'}
							<!-- The ground keeps the shape apart from the tile. -->
							<span
								class="absolute -top-[9px] -right-[11px] rounded-full bg-background ring-2 ring-background"
							>
								<span class={cn(corner, bike.status === 'due' ? due : soon)}>
									{#if bike.status === 'due'}
										<WarningIcon size={10} weight="bold" aria-hidden="true" />
									{:else}
										<ClockIcon size={10} weight="bold" aria-hidden="true" />
									{/if}
								</span>
							</span>
						{/if}
					</span>
				{/if}
				{#if open}
					<span class="min-w-0 flex-1 truncate">{label}</span>
					{#if bike !== undefined && bike.tasks > 0}
						<span class="flex flex-none gap-1">
							{#if bike.due > 0}
								<span class={cn(chip, due)}>
									<WarningIcon size={12} weight="bold" aria-hidden="true" />{bike.due}
								</span>
							{/if}
							{#if bike.soon > 0}
								<span class={cn(chip, soon)}>
									<ClockIcon size={12} weight="bold" aria-hidden="true" />{bike.soon}
								</span>
							{/if}
						</span>
					{/if}
					{#if count !== null}
						<span
							class="min-w-5 rounded-full bg-track px-1.5 text-center text-label leading-5 font-semibold text-foreground tabular-nums"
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
			class="z-50 rounded-md bg-foreground px-2.5 py-1 text-small font-semibold text-background"
		>
			{note === '' ? label : `${label} · ${note}`}
		</Tooltip.Content>
	</Tooltip.Portal>
</Tooltip.Root>
