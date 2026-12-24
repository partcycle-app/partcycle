<!-- A ride that was recorded twice: click the one to keep. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import { formatDistance, formatDuration, formatShortDate, type UnitSystem } from '#lib/format.js';
	import { keep } from '#lib/keep-ride.js';
	import { formatElevation, sourceLabel } from '#lib/rides.js';

	type Schemas = components['schemas'];

	let {
		conflict,
		bikeName,
		units
	}: {
		conflict: Schemas['ActivityConflict'];
		bikeName: string | null;
		units: UnitSystem;
	} = $props();

	const incoming = $derived(conflict.incoming);
	const single = $derived(conflict.existing.length === 0);
</script>

{#snippet choice(ride: Schemas['Activity'] | Schemas['IncomingActivity'], isIncoming: boolean)}
	<button
		type="button"
		onclick={() => {
			keep(conflict, isIncoming, ride.name ?? (isIncoming ? 'the new ride' : 'the other ride'));
		}}
		class="flex min-w-0 flex-col items-start gap-0.5 rounded-sm bg-card px-4 py-3 text-left ring-1 ring-border-strong ring-inset hover:bg-raised"
	>
		<span class="text-muted-foreground">{sourceLabel(ride.source)}</span>
		<span class="text-lead font-semibold">{formatDistance(ride.distance, units)}</span>
		<span class="text-muted-foreground">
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

<section aria-labelledby="same-ride" class="flex flex-col gap-3">
	<div>
		<h2 id="same-ride" class="text-lead font-semibold">Same ride twice</h2>
		<p class="text-muted-foreground">
			{[formatShortDate(new Date(incoming.started_at)), bikeName].filter(Boolean).join(', ')}.
			{single ? 'The other one is gone. Click to keep this one.' : 'Click the one to keep.'}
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
