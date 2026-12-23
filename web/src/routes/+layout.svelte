<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { PageProgress } from '#lib/components/loading/index.js';
	import { watchTheme } from '#lib/theme.js';
	import type { LayoutProps } from './$types';

	const { children }: LayoutProps = $props();

	$effect(() => watchTheme());

	// The first page is there: the start screen from app.html can go.
	onMount(() => document.getElementById('boot')?.remove());
</script>

<PageProgress />
{@render children()}
