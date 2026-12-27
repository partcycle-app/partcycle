<!--
  Intervals.icu, the source that brings rides on its own. A page of its own, or
  the pane beside the settings on wide screens.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import IntervalsConnection from '#lib/components/imports/intervals-connection.svelte';
	import WideIntervals from '#lib/components/imports/wide-intervals.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import { wide } from '#lib/shared/wide.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let editing = $state(false);
</script>

<svelte:head>
	<title>Intervals.icu</title>
</svelte:head>

{#snippet content()}
	<IntervalsConnection
		integration={data.integration}
		bikes={data.bikes}
		units={data.user.unit_system}
		bind:editing
	/>
{/snippet}

{#if wide.current}
	<WideIntervals bind:editing>{@render content()}</WideIntervals>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-4.5 px-4 pt-7 pb-6">
		<PageHeader title="Intervals.icu" back={{ href: resolve('/(app)/more'), label: 'Settings' }} />
		{@render content()}
	</main>
{/if}
