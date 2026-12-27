<!-- A bike of another service, or its rides without one, and where those rides go here. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import { bikeTypes, type BikeType } from '#lib/bikes/bike-type.js';
	import { isNew, type Choice } from '#lib/imports/import.js';
	import Select from '#lib/components/ui/select.svelte';

	let {
		id,
		name,
		note,
		bikes,
		create = false,
		perRide = false,
		value = $bindable(),
		type = $bindable()
	}: {
		id: string;
		name: string;
		note: string;
		bikes: components['schemas']['Bike'][];
		/** Offers to create the bike. */
		create?: boolean;
		/** Shows "Decide per ride", which does not work yet. */
		perRide?: boolean;
		value: Choice | undefined;
		/** Type of the new bike, `undefined` until chosen. */
		type?: BikeType | undefined;
	} = $props();
</script>

<!-- Beside each other where the list is wide enough, not in a pane. -->
<div class="@container">
	<div class="flex flex-col gap-2 px-4 py-3 @lg:flex-row @lg:items-center @lg:gap-4">
		<div class="min-w-0 flex-1">
			<label for={id} class="block font-medium wrap-anywhere">{name}</label>
			<p class="text-small text-muted-foreground">{note}</p>
		</div>
		<div class="flex flex-col gap-2 @lg:w-64">
			<Select {id} bind:value={() => value, (chosen) => (value = chosen)}>
				{#if create}
					<option value="create">New bike</option>
					<option value="create_retired">New bike, retired</option>
				{/if}
				{#each bikes as bike (bike.id)}
					<option value={`bike:${bike.id}`}>
						{bike.name}{(bike.retired_at ?? null) === null ? '' : ', retired'}
					</option>
				{/each}
				<option value="unassigned">No bike</option>
				{#if perRide}
					<option disabled>Decide per ride (coming soon)</option>
				{/if}
			</Select>
			{#if create && isNew(value)}
				<Select
					aria-label={`Type of ${name}`}
					bind:value={
						() => type ?? '', (chosen) => (type = bikeTypes.find((t) => t.type === chosen)?.type)
					}
				>
					<option value="">Type not set</option>
					{#each bikeTypes as option (option.type)}
						<option value={option.type}>{option.label}</option>
					{/each}
				</Select>
			{/if}
		</div>
	</div>
</div>
