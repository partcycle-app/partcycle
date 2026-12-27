<!-- Rides on a wide screen: one line each, by week and month. A row selects its ride. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { formatDuration, formatRideDistance, type UnitSystem } from '#lib/shared/format.js';
	import { formatElevation, rideDay, sourceLabel, type RidePeriod } from '#lib/rides/rides.js';
	import { cn, onPlainClick } from '#lib/utils.js';

	type Activity = components['schemas']['Activity'];

	let {
		periods,
		bikeName,
		units,
		selected,
		onselect
	}: {
		periods: RidePeriod[];
		/** Without it there is no column for the bike. */
		bikeName?: ((id: string | null | undefined) => string | null) | undefined;
		units: UnitSystem;
		selected: string | null;
		onselect: (id: string) => void;
	} = $props();

	const now = new Date();

	// Narrow tables drop what the pane says anyway; the last column shown ends the row.
	interface Column {
		label: string;
		class?: string;
		value: (ride: Activity) => string;
	}
	const numbers: Column[] = [
		{
			label: 'Distance',
			class: 'rounded-r-md text-right @3xl:rounded-none',
			value: (ride) => formatRideDistance(ride.distance, units)
		},
		{
			label: 'Moving',
			class: 'hidden rounded-r-md text-right @3xl:table-cell @4xl:rounded-none',
			value: (ride) => formatDuration(ride.moving_time)
		},
		{
			label: 'Climbed',
			class: 'hidden rounded-r-md text-right @4xl:table-cell @5xl:rounded-none',
			value: (ride) =>
				ride.elevation_gain === null || ride.elevation_gain === undefined
					? ''
					: formatElevation(ride.elevation_gain, units)
		},
		{
			label: 'Source',
			class: 'hidden rounded-r-md text-muted-foreground @5xl:table-cell',
			value: (ride) => sourceLabel(ride.source)
		}
	];
	const columns = $derived.by((): Column[] => {
		const nameOf = bikeName;
		return nameOf === undefined
			? numbers
			: [{ label: 'Bike', value: (ride) => nameOf(ride.bike_id) ?? 'No bike' }, ...numbers];
	});

	const cell = 'px-2.5 whitespace-nowrap';
	const head = 'h-touch px-2.5 text-left font-normal text-muted-foreground desktop:h-table-row';
</script>

<div class="@container">
	<table class="w-full border-separate border-spacing-0">
		<thead>
			<tr>
				<th scope="col" class={head}>Date</th>
				<th scope="col" class={head}>Ride</th>
				{#each columns as column (column.label)}
					<th scope="col" class={cn(head, column.class)}>{column.label}</th>
				{/each}
			</tr>
		</thead>
		{#each periods as period (period.key)}
			<tbody>
				<tr>
					<th
						scope="rowgroup"
						colspan={columns.length + 2}
						class="px-2.5 pt-3 pb-1.5 text-left font-semibold"
					>
						{period.label}
					</th>
				</tr>
				{#each period.rides as ride (ride.id)}
					{const current = $derived(ride.id === selected)}
					<tr
						data-row={ride.id}
						class={cn(
							'relative h-touch hover:bg-card desktop:h-table-row',
							current && 'bg-selected hover:bg-selected'
						)}
					>
						<td class={cn(cell, 'rounded-l-md text-muted-foreground')}>{rideDay(ride, now)}</td>
						<td class={cn(cell, 'w-full max-w-0 min-w-40')}>
							<!-- The link covers the row, so all of it can be clicked. -->
							<a
								href={resolve('/(app)/rides/[id]', { id: ride.id })}
								aria-current={current ? 'true' : undefined}
								title={ride.name}
								onclick={onPlainClick(() => {
									onselect(ride.id);
								})}
								class="block truncate font-medium outline-none after:absolute after:inset-0 after:rounded-md after:-outline-offset-2 after:outline-ring focus-visible:after:outline-2"
							>
								{ride.name ?? 'Ride'}
							</a>
						</td>
						{#each columns as column (column.label)}
							<td class={cn(cell, column.class)}>{column.value(ride)}</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		{/each}
	</table>
</div>
