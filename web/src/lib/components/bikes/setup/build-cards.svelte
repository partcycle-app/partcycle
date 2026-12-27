<!-- The kinds of bike to choose from, one card per catalog build. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import BikeTypeCard from '#lib/components/bikes/bike-type-card.svelte';

	let {
		builds,
		chosen,
		onchoose
	}: {
		builds: components['schemas']['CatalogBuild'][];
		/** Id of the chosen build. */
		chosen: string;
		onchoose: (id: string) => void;
	} = $props();
</script>

<div class="grid grid-cols-2 gap-2 lg:grid-cols-4">
	{#each builds as option (option.id)}
		<BikeTypeCard
			name="build"
			value={option.id}
			type={option.bike_type}
			title={option.name}
			note={`${String(option.parts.filter((p) => !p.optional).length)} parts`}
			checked={chosen === option.id}
			onchoose={() => {
				onchoose(option.id);
			}}
		/>
	{/each}
</div>
