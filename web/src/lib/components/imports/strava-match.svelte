<!-- The Strava export is read: where the rides of each bike go, then the import. -->
<script lang="ts">
	import { CheckIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import { active } from '#lib/shared/data.js';
	import {
		formatCount,
		formatDistance,
		formatShortDate,
		type UnitSystem
	} from '#lib/shared/format.js';
	import BikeMatch from './bike-match.svelte';

	let {
		strava,
		summary,
		bikes,
		units,
		onapply
	}: {
		strava: StravaExport;
		/** What the export holds. */
		summary: components['schemas']['StravaSummary'];
		/** Also the retired ones: old rides may belong to them. */
		bikes: components['schemas']['Bike'][];
		units: UnitSystem;
		/** Imports the rides as matched. */
		onapply: () => void;
	} = $props();
</script>

<section class="flex flex-col gap-3" aria-labelledby="strava-ready">
	<div class="px-4">
		<h2 id="strava-ready" class="text-lead font-semibold">
			Strava export: {formatCount(summary.rides)}
			{summary.rides === 1 ? 'ride' : 'rides'}
		</h2>
		<p class="text-small text-muted-foreground">
			{[
				'Choose where the rides of each bike go.',
				summary.already_imported > 0 ? `${String(summary.already_imported)} already here.` : '',
				summary.conflicts > 0 ? `${String(summary.conflicts)} overlap other rides.` : '',
				summary.not_rides > 0 ? `${String(summary.not_rides)} other sports left out.` : '',
				summary.implausible > 0
					? `${String(summary.implausible)} with impossible values left out.`
					: ''
			]
				.filter(Boolean)
				.join(' ')}
		</p>
	</div>
	<div class="segments">
		{#each summary.bikes.filter((b) => b.rides > 0) as bike (bike.key)}
			<BikeMatch
				id={`map-${bike.key}`}
				name={bike.key}
				note={[
					bike.rides === 1 ? '1 ride' : `${formatCount(bike.rides)} rides`,
					formatDistance(bike.distance, units),
					bike.last_ride_at ? `last ${formatShortDate(new Date(bike.last_ride_at))}` : ''
				]
					.filter(Boolean)
					.join(', ')}
				{bikes}
				create
				bind:value={strava.choices[bike.key]}
				bind:type={strava.types[bike.key]}
			/>
		{/each}
		{#if summary.without_gear > 0}
			<BikeMatch
				id="map-without-gear"
				name="Rides without a bike"
				note={summary.without_gear === 1
					? '1 ride had no bike in Strava'
					: `${formatCount(summary.without_gear)} rides had no bike in Strava`}
				bikes={active(bikes)}
				perRide
				bind:value={strava.withoutGear}
			/>
		{/if}
	</div>
	<p class="px-4 text-small text-muted-foreground">
		New bikes come without parts. You can change their name and type later.
	</p>
	<div class="flex gap-2">
		<Button
			size="lg"
			onclick={onapply}
			loading={strava.applying}
			class="flex-1 sm:flex-none desktop:h-dense desktop:text-small"
		>
			<CheckIcon aria-hidden="true" />
			Import rides
		</Button>
		<Button
			size="lg"
			variant="tonal"
			onclick={() => strava.discard()}
			disabled={strava.applying}
			class="desktop:h-dense desktop:text-small"
		>
			Discard
		</Button>
	</div>
</section>
