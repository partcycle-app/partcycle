<!-- Top of the three tabs of a wide bike page: the drawing and four figures. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import type { PartOnBike } from '#lib/drawn.js';
	import BikeDrawing from './bike-drawing.svelte';

	let {
		type,
		parts,
		figures,
		lit,
		onhover,
		onselect
	}: {
		type: components['schemas']['BikeDetail']['bike_type'];
		figures: { label: string; value: string }[];
		/** As for `BikeDrawing`. */
		parts: PartOnBike[];
		lit?: Set<string>;
		onhover?: (id: string | null) => void;
		onselect?: (id: string) => void;
	} = $props();
</script>

<!-- From tab to tab it stays where it is, see "Transitions" in layout.css. -->
<div class="flex items-center gap-8 [view-transition-name:bike-top]">
	<div class="w-70 flex-none 2xl:w-100">
		<!-- Bikes without a type yet get the gravel outline. -->
		<BikeDrawing drawing={type ?? 'gravel'} {parts} {lit} {onhover} {onselect} />
	</div>
	<dl
		class="grid flex-1 grid-cols-2 gap-segment overflow-hidden rounded-xl *:flex *:min-w-0 *:flex-col *:gap-0.5 *:rounded-xs *:bg-card *:px-4 *:py-2.5"
	>
		{#each figures as figure (figure.label)}
			<div>
				<dt class="text-muted-foreground">{figure.label}</dt>
				<dd class="truncate text-lead leading-snug font-semibold" title={figure.value}>
					{figure.value}
				</dd>
			</div>
		{/each}
	</dl>
</div>
