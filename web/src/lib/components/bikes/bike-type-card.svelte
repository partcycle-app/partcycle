<!-- One kind of bike to choose, with its drawing. Cards of one `name` are one choice. -->
<script lang="ts">
	import { cn } from '#lib/utils.js';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import type { BikeDrawing as BikeType } from '#lib/components/parts/drawing/shapes.js';

	let {
		name,
		value,
		type,
		title,
		note,
		checked,
		onchoose
	}: {
		/** The same for all cards of a choice. */
		name: string;
		value: string;
		type: BikeType;
		title: string;
		note?: string;
		checked: boolean;
		onchoose: () => void;
	} = $props();
</script>

<label
	class={cn(
		'flex cursor-pointer flex-col rounded-xl bg-card px-3.5 pt-4 pb-3 outline-ring hover:bg-raised has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2',
		checked && 'ring-2 ring-foreground ring-inset'
	)}
>
	<input type="radio" {name} {value} {checked} onchange={onchoose} class="sr-only" />
	<BikeDrawing drawing={type} parts={[]} />
	<span class="pt-2.5 leading-snug font-semibold">{title}</span>
	{#if note !== undefined}
		<span class="text-small text-muted-foreground">{note}</span>
	{/if}
</label>
