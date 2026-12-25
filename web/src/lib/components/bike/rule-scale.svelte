<!--
	The bar of a service rule: it fills with what was ridden since the last
	service, up to the thick mark of the active interval. Thin marks are the
	other intervals, a thin line runs on to the longest. Decoration: the card
	says the same in words.
-->
<script lang="ts">
	import { FactoryIcon, LightbulbIcon, UserIcon } from 'phosphor-svelte';
	import type { Status } from '#lib/garage.js';
	import type { IntervalSource, Scale } from '#lib/rule-card.js';
	import { cn } from '#lib/utils.js';

	let {
		scale,
		status,
		filled = false,
		icons = false
	}: {
		scale: Scale;
		status: Status;
		/** On an amber card. */
		filled?: boolean;
		/** Shows above each mark where the interval comes from. */
		icons?: boolean;
	} = $props();

	const sourceIcons = { manufacturer: FactoryIcon, partcycle: LightbulbIcon, own: UserIcon };
	const iconOf = (source: IntervalSource) => sourceIcons[source];
	const percent = (share: number): string => `${String(share * 100)}%`;
	const top = $derived(icons ? 30 : 0);
	// The active mark last, on top of the others.
	const marks = $derived(scale.marks.toSorted((a, b) => Number(a.active) - Number(b.active)));
</script>

<div aria-hidden="true" class={icons ? 'px-3' : 'pr-0.5'}>
	<svg width="100%" height={top + 18} class="block overflow-visible">
		{#if icons}
			{#each marks as { source, at, active, icon } (source)}
				{#if icon}
					{const Icon = $derived(iconOf(source))}
					{#if active}
						<circle
							cx={percent(at)}
							cy="12"
							r="12"
							class={filled ? 'fill-status-due' : 'fill-foreground'}
						/>
					{/if}
					<g
						transform="translate(-8 0)"
						class={active
							? filled
								? 'text-status-due-action'
								: 'text-background'
							: filled
								? 'text-status-due'
								: 'text-muted-foreground'}
					>
						<Icon x={percent(at)} y="4" width="16" height="16" weight="bold" />
					</g>
				{/if}
			{/each}
		{/if}
		{#if scale.due < 1}
			<rect
				y={top + 8}
				width="100%"
				height="2"
				rx="1"
				class={filled ? 'fill-status-due/35' : 'fill-track'}
			/>
		{/if}
		<rect
			y={top + 5}
			width={percent(scale.due)}
			height="8"
			rx="4"
			class={filled ? 'fill-status-due/20' : 'fill-track'}
		/>
		{#if scale.used > 0}
			<rect
				y={top + 5}
				width={percent(scale.used)}
				height="8"
				rx="4"
				class={filled ? 'fill-status-due' : status === 'ok' ? 'fill-gauge' : 'fill-primary'}
			/>
		{/if}
		{#each marks as { source, at, active } (source)}
			<!-- The outline in the colour of the card keeps a mark apart from the bar. -->
			<rect
				x={percent(at)}
				y={top + (active ? 0 : 3)}
				width={active ? 4 : 2}
				height={active ? 18 : 12}
				rx={active ? 2 : 1}
				transform={`translate(${active ? '-2' : '-1'} 0)`}
				stroke-width="4"
				class={cn(
					'[paint-order:stroke]',
					filled ? 'fill-status-due stroke-status-due-bg' : 'fill-foreground stroke-card'
				)}
			/>
		{/each}
	</svg>
</div>
