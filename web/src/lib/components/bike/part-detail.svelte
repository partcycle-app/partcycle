<!--
  A part with its figures, wear, rules, actions, mounted parts and history.
  The part page shows it full width; the wide bike page shows it as the
  detail panel next to the drawing (`panel`).
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowsLeftRightIcon,
		BellIcon,
		MinusCircleIcon,
		RulerIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import { partLabel } from '#lib/bike.js';
	import PartRow from '#lib/components/bike/part-row.svelte';
	import { StatusChip } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { formatDistance, formatHours, formatMonthYear, formatShortDate } from '#lib/format.js';
	import { ruleDetail, statusOf } from '#lib/garage.js';
	import type { PartView } from '#lib/part-page.js';
	import {
		formatMeasurement,
		measurementLabels,
		ruleButton,
		ruleTitle,
		wearGauge
	} from '#lib/part.js';
	import { cn } from '#lib/utils.js';

	let {
		view,
		units,
		now,
		panel = false,
		onselect
	}: {
		view: PartView;
		units: UnitSystem;
		now: Date;
		/** Shown beside the bike drawing: smaller figures, headings one level down. */
		panel?: boolean;
		/** Clicking a mounted part selects it instead of opening its page. */
		onselect?: (id: string) => void;
	} = $props();

	const part = $derived(view.part);
	const idPrefix = $derived(panel ? 'detail-' : '');

	const where = $derived.by(() => {
		const label = partLabel(part.type, part.mount?.slot ?? null);
		if (part.mount === null || part.mount === undefined) {
			return `${label} · in stock`;
		}
		const since = formatShortDate(new Date(part.mount.mounted_at), now);
		return view.bike === null
			? `${label} · mounted since ${since}`
			: `${label} · on ${view.bike.name} since ${since}`;
	});

	const about = $derived(
		[
			[part.brand, part.model].filter(Boolean).join(' '),
			part.purchased_at ? `bought ${formatMonthYear(new Date(part.purchased_at))}` : ''
		]
			.filter(Boolean)
			.join(' · ')
	);

	const [distance, distanceUnit] = $derived(formatDistance(part.usage.distance, units).split(' '));

	const rank = { due: 0, soon: 1, ok: 2 } as const;
	const rules = $derived(
		view.rules
			.map((rule) => ({ rule, status: statusOf(rule) }))
			.sort(
				(a, b) => rank[a.status] - rank[b.status] || b.rule.status.progress - a.rule.status.progress
			)
	);

	const wear = $derived(part.wear.map((entry) => ({ entry, gauge: wearGauge(entry, now) })));

	function action(name: 'service' | 'swap' | 'unmount', kind?: string): string {
		const path = resolve('/(app)/parts/[id]/[action=action]', { id: part.id, action: name });
		return kind === undefined ? path : `${path}?kind=${encodeURIComponent(kind)}`;
	}
</script>

<header>
	<p class="text-small font-medium text-muted-foreground">
		{where}
	</p>
	<svelte:element
		this={panel ? 'h2' : 'h1'}
		id={panel ? 'detail-title' : undefined}
		class={cn('mt-1 font-heading tracking-tight', panel ? 'text-title' : 'text-heading')}
	>
		{part.name}
	</svelte:element>
	{#if about}
		<p class="text-muted-foreground">{about}</p>
	{/if}
</header>

<dl class="flex items-end gap-6">
	<div class="flex flex-col-reverse">
		<dt class="text-muted-foreground">{distanceUnit} on this part</dt>
		<dd
			class={cn(
				'font-mono leading-none font-bold tabular-nums',
				panel ? 'text-title' : 'text-figure'
			)}
		>
			{distance}
		</dd>
	</div>
	<div class="flex flex-col-reverse">
		<dt class="text-muted-foreground">moving</dt>
		<dd class={cn('font-mono font-bold tabular-nums', panel ? 'text-lead' : 'text-title')}>
			{formatHours(part.usage.moving_time)}
		</dd>
	</div>
</dl>

{#each wear as { entry, gauge } (entry.kind)}
	{#if gauge !== null}
		<div class="flex flex-col gap-2 rounded-xl bg-card p-4">
			<div class="flex items-center justify-between gap-3">
				<p class="font-semibold">{gauge.label}</p>
				<p class="font-mono font-bold tabular-nums">{gauge.value}</p>
			</div>
			<svg
				role="meter"
				aria-label={`${gauge.label} wear`}
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={Math.round(gauge.used * 100)}
				aria-valuetext={`${String(Math.round(gauge.used * 100))} % of the limit`}
				viewBox="0 -3 100 16"
				preserveAspectRatio="none"
				class="h-4 w-full overflow-visible"
			>
				<rect width="100" height="10" rx="1.5" class="fill-track" />
				<rect
					width={gauge.used * 100}
					height="10"
					rx="1.5"
					class={cn(
						gauge.status === 'due' && 'fill-status-due-border',
						gauge.status === 'soon' && 'fill-status-soon-border',
						gauge.status === 'ok' && 'fill-gauge'
					)}
				/>
				<line
					x1={gauge.warnAt * 100}
					x2={gauge.warnAt * 100}
					y1="-3"
					y2="13"
					stroke-width="2"
					stroke-dasharray="3 2"
					vector-effect="non-scaling-stroke"
					class="stroke-status-soon-border"
				/>
			</svg>
			<p class="text-small text-muted-foreground">{gauge.note}</p>
		</div>
	{:else if entry.latest !== null && entry.latest !== undefined}
		<div class="flex items-center justify-between gap-3 rounded-xl bg-card p-4">
			<div>
				<p class="font-semibold">{measurementLabels[entry.kind]}</p>
				<p class="text-small text-muted-foreground">
					Measured {formatShortDate(new Date(entry.latest.measured_at), now)}
				</p>
			</div>
			<p class="font-mono text-lead font-bold tabular-nums">
				{formatMeasurement(entry.kind, entry.latest.value)}
			</p>
		</div>
	{/if}
{/each}

{#each rules as { rule, status } (rule.id)}
	{@const button = ruleButton(rule)}
	<div class="flex items-center gap-3 rounded-xl bg-card p-4">
		<div class="min-w-0 flex-1">
			<div class="flex flex-wrap items-center gap-2">
				<p class="font-semibold">{ruleTitle(rule, units)}</p>
				{#if status !== 'ok'}
					<StatusChip {status} />
				{/if}
			</div>
			<p class="flex items-center gap-1.5 text-small text-muted-foreground">
				<span class="font-mono tabular-nums">{ruleDetail(rule, units, now)}</span>
				{#if rule.notify}
					<BellIcon size={14} weight="bold" role="img" aria-label="Email reminder on" />
				{/if}
			</p>
		</div>
		{#if status !== 'ok'}
			<Button
				href={button.measure ? action('service', 'measure') : action('service', rule.kind)}
				variant="tonal"
				aria-label={`${button.label}: ${part.name}`}
				class="px-3"
			>
				{#if button.measure}
					<RulerIcon aria-hidden="true" />
				{:else}
					<WrenchIcon aria-hidden="true" />
				{/if}
				{button.label}
			</Button>
		{/if}
	</div>
{/each}

<!-- The panel is too narrow for icons next to the labels. -->
<div class={cn('grid grid-cols-3 gap-2', panel && '[&_svg]:hidden')}>
	{#if part.serviceable}
		<Button href={action('service')} class="gap-1.5 px-2 desktop:px-2">
			<WrenchIcon aria-hidden="true" />Service
		</Button>
	{/if}
	{#if part.mount !== null && part.mount !== undefined}
		<Button href={action('swap')} variant="tonal" class="gap-1.5 px-2 desktop:px-2">
			<ArrowsLeftRightIcon aria-hidden="true" />Swap
		</Button>
		<Button href={action('unmount')} variant="tonal" class="gap-1.5 px-2 desktop:px-2">
			<MinusCircleIcon aria-hidden="true" />Unmount
		</Button>
	{/if}
</div>

{#if view.children.length > 0}
	<section aria-labelledby={`${idPrefix}mounted`} class="flex flex-col">
		<svelte:element
			this={panel ? 'h3' : 'h2'}
			id={`${idPrefix}mounted`}
			class="mb-1 text-small font-medium text-muted-foreground"
		>
			Parts · {view.children.length}
		</svelte:element>
		<ul class="border-t">
			{#each view.children as row (row.id)}
				<PartRow
					{row}
					{onselect}
					class={cn(
						row.depth === 1 && 'ml-3.25 border-l-2 pl-3',
						row.depth >= 2 && 'ml-6.5 border-l-2 pl-3'
					)}
				/>
			{/each}
		</ul>
	</section>
{/if}

<section aria-labelledby={`${idPrefix}history`} class="flex flex-col gap-1.5">
	<svelte:element
		this={panel ? 'h3' : 'h2'}
		id={`${idPrefix}history`}
		class="text-small font-medium text-muted-foreground"
	>
		History
	</svelte:element>
	{#if view.history.length === 0}
		<p class="text-muted-foreground">Nothing logged yet.</p>
	{:else}
		<ol class="text-small">
			{#each view.history as entry (entry.id)}
				<li class="flex gap-3 border-b py-2 last:border-b-0">
					<time
						datetime={entry.at.toISOString()}
						class="w-24 flex-none font-mono text-muted-foreground tabular-nums"
					>
						{entry.date}
					</time>
					<span class="flex-1">{entry.text}</span>
				</li>
			{/each}
		</ol>
	{/if}
</section>
