<!--
  What a ride did to the parts of its bike: what was due or close after it,
  the other parts folded away. Rows open the part.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretDownIcon, CaretUpIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import RideShare from './ride-share.svelte';
	import { buildEffects, type EffectRow } from '#lib/rides/ride-effects.js';
	import { cn } from '#lib/utils.js';

	type Schemas = components['schemas'];

	let {
		ride,
		effects,
		units,
		panel = false
	}: {
		ride: Schemas['Activity'];
		effects: Schemas['ActivityEffects'];
		units: UnitSystem;
		/** Beside a table: denser, headings one level down. */
		panel?: boolean;
	} = $props();

	const id = $props.id();
	const { first, rest, uncounted } = $derived(
		buildEffects(effects, units, new Date(ride.started_at), new Date())
	);
	const folds = $derived(
		[
			{
				key: 'rest',
				title: count(rest.length, first.length > 0 ? ' more' : ''),
				note: rest.some((row) => row.left !== null)
					? 'Nothing due soon'
					: 'No service planned by distance',
				rows: rest
			},
			{
				key: 'uncounted',
				title: `${count(uncounted.length)} not counted`,
				note:
					ride.type === 'virtual_ride'
						? 'Wheels, tires and brakes stand still indoors'
						: 'They do not count this kind of ride',
				rows: uncounted
			}
		].filter((fold) => fold.rows.length > 0)
	);

	let open = $state<string[]>([]);

	function count(parts: number, more = ''): string {
		return `${String(parts)}${more} ${parts === 1 ? 'part' : 'parts'}`;
	}

	const line = $derived(
		cn(
			'flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised',
			panel && 'gap-2.5 px-3 desktop:min-h-row-dense desktop:py-2'
		)
	);
</script>

{#snippet part(row: EffectRow)}
	<li class="flex min-h-row-dense overflow-hidden rounded-xs bg-card">
		<!-- The bike itself has no part page. -->
		<!-- eslint-disable svelte/no-navigation-without-resolve -- both paths are resolve()d -->
		<a
			href={row.isBike
				? resolve('/(app)/bikes/[id]', { id: row.id })
				: resolve('/(app)/parts/[id]', { id: row.id })}
			class={line}
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<PartIcon type={row.type} class={panel ? 'desktop:size-5' : undefined} />
			<span class="min-w-0 flex-1">
				<span class={cn('flex items-center gap-3.5', panel && 'gap-2.5')}>
					<span class="min-w-0 flex-1">
						<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">{row.name}</span>
						<span class="block text-small text-muted-foreground">{row.note}</span>
					</span>
					<RemainingValue status={row.status} value={row.value} left={row.left} bar={false} />
				</span>
				{#if row.share !== null}
					<RideShare share={row.share} status={row.status} />
				{/if}
			</span>
		</a>
	</li>
{/snippet}

<section aria-labelledby={`${id}-title`} class="pt-1.5">
	<svelte:element
		this={panel ? 'h3' : 'h2'}
		id={`${id}-title`}
		class="px-4 pb-2 text-small font-medium text-muted-foreground"
	>
		What it did to the parts
	</svelte:element>
	{#if first.length + folds.length === 0}
		<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
			No parts were on the bike then.
		</p>
	{:else}
		<div class="segments">
			{#if first.length > 0}
				<ul class="grid grid-cols-[minmax(0,1fr)] gap-segment overflow-hidden bg-transparent!">
					{#each first as row (row.id)}
						{@render part(row)}
					{/each}
				</ul>
			{/if}
			{#each folds as fold (fold.key)}
				{const expanded = $derived(open.includes(fold.key))}
				<button
					type="button"
					aria-expanded={expanded}
					aria-controls={`${id}-${fold.key}`}
					onclick={() => {
						open = expanded ? open.filter((key) => key !== fold.key) : [...open, fold.key];
					}}
					class={cn(line, 'text-left')}
				>
					<span class="min-w-0 flex-1">
						<span class="block font-medium">{fold.title}</span>
						<span class="block text-small text-muted-foreground">{fold.note}</span>
					</span>
					{#if expanded}
						<CaretUpIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					{:else}
						<CaretDownIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					{/if}
				</button>
				{#if expanded}
					<ul
						id={`${id}-${fold.key}`}
						class="grid grid-cols-[minmax(0,1fr)] gap-segment overflow-hidden bg-transparent!"
					>
						{#each fold.rows as row (row.id)}
							{@render part(row)}
						{/each}
					</ul>
				{/if}
			{/each}
		</div>
		<div
			class="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 pt-2 text-small text-muted-foreground"
		>
			{#if [...first, ...rest].some((row) => (row.share?.label ?? null) !== null)}
				<p class="flex items-center gap-1.5">
					<span aria-hidden="true" class="h-1.5 w-4 rounded-full bg-foreground"></span>
					Added by this ride
				</p>
			{/if}
			<p>As it was right after this ride.</p>
		</div>
	{/if}
</section>
