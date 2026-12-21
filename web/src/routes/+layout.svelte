<script lang="ts">
	import './layout.css';
	import { watchTheme } from '#lib/theme.js';
	import type { LayoutProps } from './$types';

	const { children }: LayoutProps = $props();

	$effect(() => watchTheme());
</script>

{@render children()}
