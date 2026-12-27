<!-- A ride that was recorded twice: pick the one to keep, Undo is in the toast. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import {
		formatDuration,
		formatRideDistance,
		formatShortDate,
		type UnitSystem
	} from '#lib/shared/format.js';
	import { keep } from '#lib/rides/keep-ride.js';
	import { formatElevation, sourceLabel } from '#lib/rides/rides.js';

	type Schemas = components['schemas'];

	let {
		conflict,
		bikeName,
		units,
		wide = false
	}: {
		conflict: Schemas['ActivityConflict'];
		bikeName: string | null;
		units: UnitSystem;
		/** Across a wide page: the choices beside the words. */
		wide?: boolean;
	} = $props();

	const id = $props.id();
	const incoming = $derived(conflict.incoming);
	const single = $derived(conflict.existing.length === 0);
	/** Names only help where they differ. */
	const named = $derived(conflict.existing.some((ride) => ride.name !== incoming.name));
</script>

{#snippet choice(ride: Schemas['Activity'] | Schemas['IncomingActivity'], isIncoming: boolean)}
	<button
		type="button"
		onclick={() => {
			keep(conflict, isIncoming, ride.name ?? (isIncoming ? 'the new ride' : 'the other ride'));
		}}
		class="flex min-w-0 flex-col items-start rounded-sm bg-card px-4 py-3.5 text-left text-small text-muted-foreground ring-1 ring-border-strong ring-inset hover:bg-raised desktop:py-3"
	>
		<span>{sourceLabel(ride.source)}</span>
		<span class="text-title font-semibold text-foreground desktop:text-lead">
			{formatRideDistance(ride.distance, units)}
		</span>
		{#if named}
			<span class="w-full truncate text-foreground">{ride.name ?? 'Ride'}</span>
		{/if}
		<span>
			{[
				formatDuration(ride.moving_time),
				ride.elevation_gain === null || ride.elevation_gain === undefined
					? ''
					: formatElevation(ride.elevation_gain, units)
			]
				.filter(Boolean)
				.join(', ')}
		</span>
	</button>
{/snippet}

<section
	aria-labelledby={`${id}-title`}
	class={wide
		? 'grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)] items-center gap-4 rounded-xl bg-panel p-4'
		: 'flex flex-col gap-3'}
>
	<div class={wide ? 'px-2' : 'px-4'}>
		<h2 id={`${id}-title`} class="text-lead font-semibold">Same ride twice</h2>
		<p class="text-small text-muted-foreground">
			{[formatShortDate(new Date(incoming.started_at)), bikeName].filter(Boolean).join(', ')}.
			{single ? 'The other one is gone. Pick this one to keep it.' : 'Pick the one to keep.'}
		</p>
	</div>
	<div
		class="grid grid-cols-2 gap-segment *:first:rounded-tl-xl *:first:rounded-bl-xl *:nth-[2n]:rounded-r-xl"
	>
		{@render choice(incoming, true)}
		{#each conflict.existing as ride (ride.id)}
			{@render choice(ride, false)}
		{/each}
	</div>
</section>
