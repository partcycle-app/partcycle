<!--
	Our own icons for part types. The shapes are those of design/icons/ (a test
	compares them); a bike has a general one.
-->
<script lang="ts">
	import { BicycleIcon } from 'phosphor-svelte';
	import { cn } from '#lib/utils.js';
	import { iconOf, type IconFor } from './icons.js';

	let { type, class: className }: { type: IconFor; class?: string } = $props();

	const icon = $derived(iconOf[type]);
	const size = $derived(cn('size-6 flex-none', className));
</script>

{#if icon === 'bike'}
	<BicycleIcon class={size} aria-hidden="true" />
{:else}
	<svg
		aria-hidden="true"
		viewBox="0 0 24 24"
		fill="none"
		stroke="currentColor"
		stroke-width="1.7"
		stroke-linecap="round"
		stroke-linejoin="round"
		class={size}
	>
		{#if icon === 'bearing'}
			<circle cx="12" cy="12" r="9" />
			<circle cx="12" cy="12" r="4" />
			<path
				d="M12 5.5h.01M18.5 12h.01M12 18.5h.01M5.5 12h.01M16.6 7.4h.01M16.6 16.6h.01M7.4 16.6h.01M7.4 7.4h.01"
				stroke-width="2.6"
			/>
		{:else if icon === 'brake'}
			<path d="M10.4 4.6a8.5 8.5 0 1 0 9 9" />
			<circle cx="11" cy="13" r="2.6" />
			<path
				d="m14.1 2.7 7.2 7.2a1.5 1.5 0 0 1 0 2.1l-1.2 1.2a1.5 1.5 0 0 1-2.1 0L10.8 6a1.5 1.5 0 0 1 0-2.1L12 2.7a1.5 1.5 0 0 1 2.1 0Z"
			/>
		{:else if icon === 'brake-pads'}
			<path
				d="M5 4h4v16H5a1.5 1.5 0 0 1-1.5-1.5v-13A1.5 1.5 0 0 1 5 4ZM15 4h4a1.5 1.5 0 0 1 1.5 1.5v13A1.5 1.5 0 0 1 19 20h-4Z"
			/>
			<path d="M12 2.5v19" />
		{:else if icon === 'cassette'}
			<path
				fill="currentColor"
				stroke="none"
				fill-rule="evenodd"
				d="M21.12 10.77L23.18 11.35L23.18 12.65L21.12 13.23L20.75 14.84L22.36 16.26L21.79 17.44L19.68 17.07L18.65 18.36L19.48 20.33L18.46 21.15L16.72 19.9L15.23 20.61L15.12 22.76L13.85 23.05L12.82 21.16L11.18 21.16L10.15 23.05L8.88 22.76L8.77 20.61L7.28 19.9L5.54 21.15L4.52 20.33L5.35 18.36L4.32 17.07L2.21 17.44L1.64 16.26L3.25 14.84L2.88 13.23L0.82 12.65L0.82 11.35L2.88 10.77L3.25 9.16L1.64 7.74L2.21 6.56L4.32 6.93L5.35 5.64L4.52 3.67L5.54 2.85L7.28 4.1L8.77 3.39L8.88 1.24L10.15 0.95L11.18 2.84L12.82 2.84L13.85 0.95L15.12 1.24L15.23 3.39L16.72 4.1L18.46 2.85L19.48 3.67L18.65 5.64L19.68 6.93L21.79 6.56L22.36 7.74L20.75 9.16ZM4.5 12a7.5 7.5 0 1 0 15 0a7.5 7.5 0 1 0 -15 0ZM5.8 12a6.2 6.2 0 1 0 12.4 0a6.2 6.2 0 1 0 -12.4 0ZM7.4 12a4.6 4.6 0 1 0 9.2 0a4.6 4.6 0 1 0 -9.2 0ZM8.6 12a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0 -6.8 0ZM10.3 12a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0Z"
			/>
		{:else if icon === 'chain'}
			<rect x="2.5" y="8.5" width="10" height="7" rx="3.5" />
			<rect x="11.5" y="8.5" width="10" height="7" rx="3.5" />
			<path d="M6 12h.01M18 12h.01M12 12h.01" stroke-width="2.4" />
		{:else if icon === 'cockpit'}
			<path d="M4 6.5h10c4 0 6 2.2 6 5.2 0 3.2-2.3 5.3-5.5 5.3H10" />
			<path d="M4 4v5M15.5 6.5 18 3.5" />
		{:else if icon === 'fork'}
			<path d="M12 2.5V7M7.5 21V7h9v14M5.5 12.5h4M14.5 12.5h4" />
		{:else if icon === 'headset'}
			<ellipse cx="12" cy="6.5" rx="7.5" ry="3" />
			<path
				d="M4.5 6.5V10c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3V6.5M4.5 14v3.5c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3V14"
			/>
		{:else if icon === 'hub'}
			<path
				d="M7 4.5v15M17 4.5v15M7 8.5c3 1.5 7 1.5 10 0M7 15.5c3-1.5 7-1.5 10 0M2.5 12H7M17 12h4.5"
			/>
		{:else if icon === 'rotor'}
			<circle cx="12" cy="12" r="9" />
			<circle cx="12" cy="12" r="2.6" />
			<path
				d="M12 9.4C12 7 13 5 14.8 3.6M14.5 11.2c2.3-.7 4.5-.4 6.2.9M13.5 14.1c1.3 1.9 1.8 4 1.3 6.1M10.5 14.1c-1.5 1.9-3.4 2.9-5.6 2.9M9.5 11.2C7.2 10.5 5.6 9 4.9 7"
			/>
		{:else if icon === 'shock'}
			<g transform="rotate(45 12 12)">
				<circle cx="12" cy="1.4" r="2.1" />
				<circle cx="12" cy="22.6" r="2.1" />
				<rect x="8.2" y="5.6" width="7.6" height="9" rx="1.6" />
				<path d="M12 3.5V5.6M12 14.6V20.5M8.2 9.2H15.8M9.6 17.6H14.4" />
			</g>
		{:else if icon === 'tire'}
			<path d="M3.5 20.5C3.5 11.1 11.1 3.5 20.5 3.5" />
			<path d="M10.5 20.5c0-5.5 4.5-10 10-10" />
			<path d="M4 16l3.2.9M5.9 11.3l2.9 1.7M9.2 7.5l2 2.7M13.7 4.9l1.1 3.2" />
		{:else}
			<!-- wheel -->
			<circle cx="12" cy="12" r="9.3" stroke-width="2.6" />
			<circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none" />
			<path
				d="M13.37 10.99L19.73 14.07M11.81 13.69L17.66 17.66M13.56 12.68L14.07 19.73M10.44 12.68L9.93 19.73M12.19 13.69L6.34 17.66M10.63 10.99L4.27 14.07M10.63 13.01L4.27 9.93M12.19 10.31L6.34 6.34M10.44 11.32L9.93 4.27M13.56 11.32L14.07 4.27M11.81 10.31L17.66 6.34M13.37 13.01L19.73 9.93"
				stroke-width=".75"
			/>
		{/if}
	</svg>
{/if}
