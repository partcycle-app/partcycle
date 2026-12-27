<!-- Top of the three tabs of a wide bike page: the drawing and four figures. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import type { PartOnBike } from '#lib/parts/drawn.js';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import FigureTiles from '#lib/components/parts/drawing/figure-tiles.svelte';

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
	<FigureTiles {figures} />
</div>
