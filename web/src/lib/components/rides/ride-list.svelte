<!-- Rides as a list, each leading to its page. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import ListRow from '#lib/components/ui/list-row.svelte';
	import {
		formatRideDistance,
		formatShortDate,
		formatWeekday,
		type UnitSystem
	} from '#lib/shared/format.js';

	type Activity = components['schemas']['Activity'];

	let {
		rides,
		units,
		note,
		weekdays = false
	}: {
		rides: Activity[];
		units: UnitSystem;
		/** After the distance, e.g. the bike. */
		note: (ride: Activity) => string;
		/** "Mon" instead of the date, for the rides of this week. */
		weekdays?: boolean;
	} = $props();

	function day(ride: Activity): string {
		const at = new Date(ride.started_at);
		return weekdays ? formatWeekday(at) : formatShortDate(at);
	}
</script>

<ul class="segments">
	{#each rides as ride (ride.id)}
		<ListRow
			title={ride.name ?? 'Ride'}
			aside={day(ride)}
			at={new Date(ride.started_at)}
			href={resolve('/(app)/rides/[id]', { id: ride.id })}
		>
			{#snippet below()}
				<span class="mt-0.5 block text-small wrap-anywhere text-muted-foreground">
					<span class="text-foreground">{formatRideDistance(ride.distance, units)}</span>, {note(
						ride
					)}
				</span>
			{/snippet}
		</ListRow>
	{/each}
</ul>
