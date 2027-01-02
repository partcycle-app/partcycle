<!-- Delete a bike that was entered by mistake. -->
<script lang="ts">
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import DeleteForm from '#lib/components/ui/delete-form.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';

	let {
		bike,
		units,
		ondone,
		onretire,
		onclose
	}: {
		bike: components['schemas']['BikeDetail'];
		units: UnitSystem;
		ondone: () => void;
		onretire: () => void;
		onclose: () => void;
	} = $props();

	const ridden = $derived(bike.usage.distance > 0);
</script>

<Sheet
	submits="Delete"
	title="Delete bike"
	subtitle={bike.name}
	label={`Delete ${bike.name}`}
	{onclose}
>
	<DeleteForm
		what="bike"
		remove={() => api.DELETE('/v1/bikes/{id}', { params: { path: { id: bike.id } } })}
		{ondone}
		retire={ridden && bike.retired_at === null ? { onclick: onretire } : null}
	>
		{#if ridden}
			<li>Its rides stay, without a bike.</li>
			<li>
				Parts lose the distance they rode on it, up to {formatDistance(bike.usage.distance, units)}.
			</li>
		{/if}
		{#if bike.components.length > 0}
			<li>The parts on it go to stock.</li>
		{/if}
		<li>Services and reminders of the bike itself are deleted with it.</li>
	</DeleteForm>
</Sheet>
