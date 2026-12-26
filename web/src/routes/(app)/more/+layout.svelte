<!-- On wide screens the settings stay, and the pages below them open in the pane. -->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import Settings from '#lib/components/settings/settings.svelte';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	const wide = new MediaQuery('min-width: 80rem');
</script>

{#if wide.current}
	<main class="flex flex-col gap-3 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105">
		<div class="flex max-w-6xl flex-col gap-3">
			<Settings {data} />
		</div>
		{@render children()}
	</main>
{:else}
	{@render children()}
{/if}
