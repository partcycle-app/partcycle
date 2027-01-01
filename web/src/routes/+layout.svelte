<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { onNavigate } from '$app/navigation';
	import Scrollbar from '#lib/components/ui/scrollbar.svelte';
	import { dropEarly } from '#lib/api/early.js';
	import { PageProgress } from '#lib/components/loading/index.js';
	import { watchTheme } from '#lib/shared/theme.js';
	import { pageTransition } from '#lib/shared/transition.js';
	import type { LayoutProps } from './$types';

	const { children }: LayoutProps = $props();

	$effect(() => watchTheme());

	// Swiping back already moves the page on some phones; once is enough.
	let swiped = false;
	onNavigate((navigation) => {
		const skip = swiped;
		swiped = false;
		return skip ? undefined : pageTransition(navigation);
	});

	// The first page is there: the start screen from app.html can go.
	onMount(() => {
		document.getElementById('boot')?.remove();
		dropEarly();
	});
</script>

<svelte:window onpopstate={(event: PopStateEvent) => (swiped = event.hasUAVisualTransition)} />

<PageProgress />
{@render children()}
<!-- Beside the pane at the right edge where there is one: it scrolls the page only. -->
<Scrollbar
	class="fixed top-0 right-0 z-30 [body:has([data-pane])_&]:right-86 2xl:[body:has([data-pane])_&]:right-98"
/>
