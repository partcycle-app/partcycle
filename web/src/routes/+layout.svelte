<script lang="ts">
	import './layout.css';
	import favicon from '#lib/assets/favicon.svg';
	import { watchTheme } from '#lib/theme.js';
	import type { LayoutProps } from './$types';

	const { children }: LayoutProps = $props();

	$effect(() => watchTheme());
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{@render children()}
