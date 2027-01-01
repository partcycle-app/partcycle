<!--
	What was done to a part, next to the word for it. Part icons show a thing on
	the bike, these a tool, a supply or a movement. The shapes of our own are
	those of design/icons/ (a test compares them).
-->
<script lang="ts">
	import { cn } from '#lib/utils.js';
	import type { Happening } from '#lib/service/service.js';
	import { iconOf } from './icons.js';

	let { kind, class: className }: { kind: Happening; class?: string } = $props();

	const icon = $derived(iconOf[kind]);
	const size = $derived(cn('size-6 flex-none', className));
</script>

{#if typeof icon === 'string'}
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
		{#if icon === 'air-can'}
			<circle cx="8.5" cy="3.2" r="1.7" />
			<path d="M4.5 5.5h8v7.5h-8ZM8.5 15.8v3M6 15.8h5" />
			<circle cx="8.5" cy="20.6" r="1.7" />
			<path d="M19 13V4M16 7l3-3 3 3" />
		{:else if icon === 'clean'}
			<g transform="rotate(45 12 12)">
				<path
					d="M10.4 8.5V1a1.6 1.6 0 0 1 3.2 0v7.5M6 8.5h12v4H6ZM7 12.5V19M12 12.5V19M17 12.5V19"
				/>
			</g>
			<path d="M19 19.5h.01" stroke-width="3" />
		{:else if icon === 'damper'}
			<path
				d="M5.5 7v12.5a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V7M12 1.8V12M8.5 12h7v2.8h-7ZM5.5 9.5h3M15.5 9.5h3"
			/>
		{:else if icon === 'grease'}
			<path d="M4.5 2.5h15M5.5 2.5 8.5 15h7l3-12.5M9.5 15v3h5v-3M12 21.5h.01" />
		{:else if icon === 'lower-legs'}
			<path d="M5.5 2.5v5M18.5 2.5v5M5.5 14.5h13M12 2.5v7.5M9 7.3l3 3 3-3" />
			<path d="M5.5 12v8M18.5 12v8" stroke-width="3.6" />
		{:else if icon === 'lube'}
			<path d="M2.5 20.5 4.5 12.5h7.5l2 8ZM6 12.5V9h4.5v3.5M13 16.5 20.8 5.5" />
			<path
				d="M20.8 10.5c1 1.3 1.5 2.1 1.5 2.9a1.5 1.5 0 0 1-3 0c0-.8.5-1.6 1.5-2.9Z"
				stroke-width="1.5"
			/>
		{:else if icon === 'ratchet'}
			<path
				d="M11 4.2L15.45 8.4L17.22 6.78L17.4 12.9L19.8 13L15.6 17.45L17.22 19.22L11.1 19.4L11 21.8L6.55 17.6L4.78 19.22L4.6 13.1L2.2 13L6.4 8.55L4.78 6.78L10.9 6.6Z"
			/>
			<circle cx="11" cy="13" r="2.2" />
			<path d="M21.8 2.8 16.8 6.9" />
		{:else if icon === 'sealant'}
			<path d="M9.5 2.5h5v3.5l2.5 3.5v10a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2v-10L9.5 6ZM7 13.5h10" />
		{:else if icon === 'truing'}
			<rect x="9.7" y="2.5" width="4.6" height="19" rx="2.3" />
			<path d="M1.5 12h5M4.3 9.3 7 12l-2.7 2.7M22.5 12h-5M19.7 9.3 17 12l2.7 2.7" />
		{:else}
			<!-- wax -->
			<path
				d="M4 9.5h16v7a3.5 3.5 0 0 1-3.5 3.5h-9A3.5 3.5 0 0 1 4 16.5ZM4 12H1.8M20 12h2.2M9 2.8c-1.3 1.3 1.3 2.2 0 3.7M15 2.8c-1.3 1.3 1.3 2.2 0 3.7"
			/>
		{/if}
	</svg>
{:else}
	{const General = $derived(icon)}
	<General class={size} aria-hidden="true" />
{/if}
