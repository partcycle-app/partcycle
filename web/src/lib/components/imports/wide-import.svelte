<!-- The import page on wide screens: what happened last in the middle, the ways to add rides in the pane. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { ClockCounterClockwiseIcon } from 'phosphor-svelte';
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import type { FileUpload, UploadTarget } from '#lib/imports/file-upload.svelte.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import AddRidesPane from './add-rides-pane.svelte';
	import StravaSteps from './strava-steps.svelte';

	let {
		bikes,
		files,
		strava,
		target = $bindable(),
		dragging,
		choose,
		intervals,
		status,
		result
	}: {
		/** Without the retired ones. */
		bikes: components['schemas']['Bike'][];
		files: FileUpload;
		strava: StravaExport;
		target: UploadTarget;
		/** Files are being dragged over the page. */
		dragging: boolean;
		/** Opens the file dialog, for rides and the export. */
		choose: () => void;
		intervals: components['schemas']['Integration'] | null;
		/** The Strava export on its way. */
		status: Snippet;
		/** What the last import brought, `null` without one. */
		result: Snippet | null;
	} = $props();
</script>

<main class="flex flex-col gap-3 px-7 pt-5 pr-93 pb-6 2xl:pr-105">
	<PageHeader
		title="Import"
		back={{ href: resolve('/(app)/rides'), label: 'Rides', phone: true }}
	/>

	{@render status()}

	<AddRidesPane {bikes} {files} {strava} bind:target {dragging} {choose} {intervals} />

	{#if result !== null}
		{@render result()}
	{:else if strava.free}
		<StravaSteps maxSize={strava.maxSize} />
	{/if}

	<section aria-labelledby="earlier-imports">
		<h2 id="earlier-imports" class="px-4 pt-1.5 pb-2 text-lead font-semibold">Earlier imports</h2>
		<div class="segments text-small">
			<ComingSoonRow
				icon={ClockCounterClockwiseIcon}
				title="What each import brought"
				note="Files, added and skipped rides"
			/>
		</div>
	</section>
</main>
