<!--
  Bike side view with status markers. The drawing is decorative; the markers
  carry the information and link to the part (single parts) or to the group in
  the part tree below (wheels). Everything is repeated in the tree, so nobody
  has to hit a small marker.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CheckIcon, ClockIcon, WarningIcon } from 'phosphor-svelte';
	import type { GroupKey, Marker } from '#lib/bike.js';
	import { anchors, type BikeDrawing } from './anchors.js';
	import FullSuspension from './drawings/full-suspension.svelte';
	import Gravel from './drawings/gravel.svelte';
	import Hardtail from './drawings/hardtail.svelte';
	import Road from './drawings/road.svelte';
	import { leaderEnd, placeMarkers, view } from './layout.js';

	let {
		drawing,
		name,
		markers,
		onGroup
	}: {
		drawing: BikeDrawing;
		/** Bike name, for the drawing's accessible label. */
		name: string;
		markers: Marker[];
		/** A wheel marker was chosen: open that group in the tree and scroll to it. */
		onGroup: (key: GroupKey) => void;
	} = $props();

	const placed = $derived(placeMarkers(markers, anchors[drawing]));

	function select(event: MouseEvent, marker: Marker): void {
		if ('group' in marker.target) {
			event.preventDefault();
			onGroup(marker.target.group);
		}
	}
</script>

<svg
	role="group"
	aria-label={`${name} with part status`}
	viewBox={`${String(view.x)} ${String(view.y)} ${String(view.width)} ${String(view.height)}`}
	fill="none"
	stroke-linecap="round"
	stroke-linejoin="round"
	class="mx-auto block h-auto w-full max-w-[520px] overflow-visible"
>
	{#if drawing === 'road'}
		<Road />
	{:else if drawing === 'hardtail'}
		<Hardtail />
	{:else if drawing === 'full_suspension'}
		<FullSuspension />
	{:else}
		<Gravel />
	{/if}

	{#each placed as { marker, at, pill } (marker.anchor)}
		<a
			href={'part' in marker.target
				? resolve('/(app)/parts/[id]', { id: marker.target.part })
				: `#group-${marker.target.group}`}
			aria-label={marker.label}
			onclick={(e) => {
				select(e, marker);
			}}
			class="marker"
		>
			{#if at.target !== undefined}
				<line
					x1={at.x}
					y1={at.y}
					x2={at.target.x}
					y2={at.target.y}
					stroke="var(--token-color-illustration-leader)"
					stroke-width="1.3"
					stroke-dasharray="2 3"
				/>
				<circle
					cx={at.target.x}
					cy={at.target.y}
					r="2.2"
					fill="var(--token-color-illustration-leader)"
				/>
			{/if}
			{#if pill === null}
				<circle class="hit" cx={at.x} cy={at.y} r="17" fill="transparent" />
				<circle
					cx={at.x}
					cy={at.y}
					r="8"
					fill="var(--token-color-status-ok-bg)"
					stroke="var(--token-color-status-ok-fg)"
					stroke-width="1.5"
				/>
				<CheckIcon
					x={at.x - 5}
					y={at.y - 5}
					width="10"
					height="10"
					weight="bold"
					color="var(--token-color-status-ok-fg)"
				/>
			{:else}
				{@const end = leaderEnd(at, pill)}
				{@const due = marker.status === 'due'}
				<line
					x1={at.x}
					y1={at.y}
					x2={end.x}
					y2={end.y}
					stroke="var(--token-color-status-{marker.status}-border)"
					stroke-width="1.5"
				/>
				{#if due}
					<circle cx={at.x} cy={at.y} r="6" fill="var(--token-color-status-due-bg)" />
					<circle
						cx={at.x}
						cy={at.y}
						r="10"
						stroke="var(--token-color-status-due-border)"
						stroke-width="1.5"
						opacity=".45"
					/>
				{:else}
					<circle
						cx={at.x}
						cy={at.y}
						r="7"
						fill="var(--token-color-illustration-ground)"
						stroke="var(--token-color-status-soon-border)"
						stroke-width="2"
						stroke-dasharray="4 3"
					/>
				{/if}
				<rect
					class="hit"
					x={pill.x}
					y={pill.y}
					width={pill.width}
					height={pill.height}
					rx="12"
					fill={due ? 'var(--token-color-status-due-bg)' : 'var(--token-color-illustration-ground)'}
					stroke="var(--token-color-status-{marker.status}-border)"
					stroke-width="1.5"
					stroke-dasharray={due ? undefined : '4 3'}
				/>
				{#if due}
					<WarningIcon
						x={pill.x + 9}
						y={pill.y + 5}
						width="14"
						height="14"
						weight="bold"
						color="var(--token-color-status-due-fg)"
					/>
				{:else}
					<ClockIcon
						x={pill.x + 9}
						y={pill.y + 5}
						width="14"
						height="14"
						weight="bold"
						color="var(--token-color-status-soon-fg)"
					/>
				{/if}
				<text
					x={pill.x + 27}
					y={pill.y + 16.5}
					font-size="12"
					font-weight="600"
					fill="var(--token-color-status-{marker.status}-fg)"
				>
					{marker.text}
				</text>
			{/if}
		</a>
	{/each}
</svg>

<style>
	.marker {
		cursor: pointer;
		outline: none;
	}
	.marker:focus-visible .hit {
		stroke: var(--token-color-brand);
		stroke-width: 2.5;
		stroke-dasharray: none;
	}
	.marker:focus-visible circle.hit {
		fill: transparent;
	}
	text {
		font-family: inherit;
	}
</style>
