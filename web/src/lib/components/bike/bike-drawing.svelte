<!--
  Bike side view, all grey; due parts light up in amber. On the wide bike page
  the selected part and the one under the pointer show in the foreground
  colour, and a mouse can point at and pick parts in the drawing too. It is
  decoration: the list next to it names every part and works with keys.
-->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import type { DrawnPart, PartOnBike } from '#lib/drawn.js';
	import FullSuspension from './drawings/full-suspension.svelte';
	import Gravel from './drawings/gravel.svelte';
	import Hardtail from './drawings/hardtail.svelte';
	import Road from './drawings/road.svelte';
	import { shapesOf, viewBox, type BikeDrawing } from './shapes.js';

	let {
		drawing,
		parts,
		lit = new Set(),
		onhover,
		onselect
	}: {
		drawing: BikeDrawing;
		parts: PartOnBike[];
		/** Ids of the selected part and those under the pointer in the list. */
		lit?: Set<string>;
		/** A part under the pointer, `null` when it leaves. */
		onhover?: (id: string | null) => void;
		onselect?: (id: string) => void;
	} = $props();

	const drawings = {
		road: Road,
		gravel: Gravel,
		hardtail: Hardtail,
		full_suspension: FullSuspension
	};
	const Bike = $derived(drawings[drawing]);

	// Small parts lie on top of large ones, so each can be seen and pointed at.
	const order: DrawnPart[] = [
		'front_tire',
		'rear_tire',
		'front_wheel',
		'rear_wheel',
		'fork',
		'rear_shock',
		'cassette',
		'front_rotor',
		'rear_rotor',
		'chain',
		'headset',
		'bottom_bracket',
		'front_hub',
		'rear_hub',
		'pads_front',
		'pads_rear'
	];
	const drawn = $derived(
		order.flatMap((place) =>
			parts
				.filter((part) => part.drawn === place)
				.flatMap((part) =>
					shapesOf(drawing, place).map((shape) => ({
						...shape,
						id: part.id,
						due: part.status === 'due',
						lit: lit.has(part.id)
					}))
				)
		)
	);

	const pointer: Attachment<SVGElement> = (svg) => {
		const partAt = (event: Event): string | null =>
			event.target instanceof SVGElement ? (event.target.dataset.part ?? null) : null;
		const over = (event: Event): void => onhover?.(partAt(event));
		const leave = (): void => onhover?.(null);
		const click = (event: Event): void => {
			const id = partAt(event);
			if (id !== null) {
				onselect?.(id);
			}
		};
		svg.addEventListener('pointerover', over);
		svg.addEventListener('pointerleave', leave);
		svg.addEventListener('click', click);
		return () => {
			svg.removeEventListener('pointerover', over);
			svg.removeEventListener('pointerleave', leave);
			svg.removeEventListener('click', click);
		};
	};
</script>

{#snippet layer(behind: boolean)}
	{#each drawn as shape, index (index)}
		{#if (shape.behind ?? false) === behind && (shape.due || shape.lit)}
			{#if shape.due && shape.lit}
				<!-- Still due, so it stays amber and gets an outline instead. -->
				<path d={shape.d} stroke-width={shape.width + 6} class="stroke-foreground" />
			{/if}
			<path
				d={shape.d}
				stroke-width={shape.width}
				class={[
					shape.due ? 'stroke-primary' : 'stroke-foreground',
					shape.fill && (shape.due ? 'fill-primary' : 'fill-foreground')
				]}
			/>
		{/if}
	{/each}
{/snippet}

<svg
	aria-hidden="true"
	{viewBox}
	fill="none"
	stroke-linejoin="round"
	class="mx-auto block h-auto w-full max-w-[520px]"
	{@attach onselect !== undefined && pointer}
>
	<Bike>
		{#snippet behind()}{@render layer(true)}{/snippet}
	</Bike>
	{@render layer(false)}
	{#if onselect !== undefined}
		{#each drawn as shape, index (index)}
			<path
				d={shape.d}
				data-part={shape.id}
				stroke-width={Math.max(shape.width, 16)}
				pointer-events={shape.fill ? 'all' : 'stroke'}
				class="cursor-pointer"
			/>
		{/each}
	{/if}
</svg>
