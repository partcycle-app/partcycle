<!-- The bike that uploaded rides go to. Its label is for `ride-bike`. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import Select from '#lib/components/ui/select.svelte';
	import type { UploadTarget } from '#lib/imports/file-upload.svelte.js';

	let {
		bikes,
		target = $bindable()
	}: {
		/** Without the retired ones. */
		bikes: components['schemas']['Bike'][];
		target: UploadTarget;
	} = $props();

	const defaultBike = $derived(bikes.find((b) => b.is_default));
</script>

<Select id="ride-bike" class="min-w-0 flex-1" bind:value={target}>
	<option value="default">
		{defaultBike === undefined ? 'No bike' : `${defaultBike.name} (default)`}
	</option>
	{#each bikes.filter((b) => !b.is_default) as bike (bike.id)}
		<option value={bike.id}>{bike.name}</option>
	{/each}
	{#if defaultBike !== undefined}
		<option value="none">No bike</option>
	{/if}
</Select>
