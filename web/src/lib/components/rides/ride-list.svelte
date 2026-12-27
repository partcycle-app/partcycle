<!-- Rides as a list, each leading to its page. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { formatRideDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';

	type Activity = components['schemas']['Activity'];

	let {
		rides,
		units,
		note,
		weekdays = false
	}: {
		rides: Activity[];
		units: UnitSystem;
		/** The line below the name, e.g. the bike. */
		note: (ride: Activity) => string;
		/** "Mon" instead of the date, for the rides of this week. */
		weekdays?: boolean;
	} = $props();

	const weekday = new Intl.DateTimeFormat('en-US', { weekday: 'short' });

	function day(ride: Activity): string {
		const at = new Date(ride.started_at);
		return weekdays ? weekday.format(at) : formatShortDate(at);
	}
</script>

<ul class="segments">
	{#each rides as ride (ride.id)}
		<li class="flex overflow-hidden desktop:min-h-row-dense">
			<a
				href={resolve('/(app)/rides/[id]', { id: ride.id })}
				class="flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised desktop:py-2 desktop:text-small"
			>
				<span class="min-w-0 flex-1">
					<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">
						{ride.name ?? 'Ride'}
					</span>
					<span class="block truncate text-small text-muted-foreground">{note(ride)}</span>
				</span>
				<span class="flex-none text-right">
					<span class="block font-semibold">{formatRideDistance(ride.distance, units)}</span>
					<span class="block text-small text-muted-foreground">{day(ride)}</span>
				</span>
			</a>
		</li>
	{/each}
</ul>
