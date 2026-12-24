<!-- A bike of another service, or its rides without one, and where those rides go here. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import type { Choice } from '#lib/import.js';
	import Select from '#lib/components/ui/select.svelte';

	let {
		id,
		name,
		note,
		bikes,
		create = false,
		perRide = false,
		value = $bindable()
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
	} = $props();
</script>

<div class="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:gap-4">
	<div class="min-w-0 flex-1">
		<label for={id} class="block font-medium wrap-anywhere">{name}</label>
		<p class="text-small text-muted-foreground">{note}</p>
	</div>
	<Select {id} class="sm:w-64" bind:value={() => value, (chosen) => (value = chosen)}>
		{#if create}
			<option value="create">New bike</option>
			<option value="create_retired">New bike, retired</option>
		{/if}
		{#each bikes as bike (bike.id)}
			<option value={`bike:${bike.id}`}>{bike.name}</option>
		{/each}
		<option value="unassigned">No bike</option>
		{#if perRide}
			<option disabled>Decide per ride (coming soon)</option>
		{/if}
	</Select>
</div>
