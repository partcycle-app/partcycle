<!-- The ways to add rides on wide screens: a pane with a field to drop files on. -->
<script lang="ts">
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import type { FileUpload, UploadTarget } from '#lib/imports/file-upload.svelte.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import { cn } from '#lib/utils.js';
	import IntervalsRow from './intervals-row.svelte';
	import RideTarget from './ride-target.svelte';

	let {
		bikes,
		files,
		strava,
		target = $bindable(),
		dragging,
		choose,
		intervals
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
	} = $props();
</script>

<SidePane aria-labelledby="add-rides" class="gap-4 p-6 text-small">
	<h2 id="add-rides" class="text-title font-semibold">Add rides</h2>
	<div
		class={cn(
			'flex flex-col items-center rounded-xl border-2 border-dashed border-border-strong px-6 py-10 text-center',
			dragging && 'border-foreground bg-raised'
		)}
	>
		<UploadSimpleIcon size={32} aria-hidden="true" />
		<p class="mt-2.5 text-lead font-semibold">Drop files here</p>
		<p class="mt-1 mb-4.5 text-muted-foreground">FIT, GPX, TCX or a Strava ZIP</p>
		<Button
			variant={strava.current?.status === 'ready' ? 'tonal' : 'default'}
			onclick={choose}
			loading={files.busy}
		>
			{files.busy ? files.progress : 'Choose files'}
		</Button>
	</div>
	{#if bikes.length > 0}
		<div class="flex items-center gap-3">
			<label for="ride-bike" class="text-muted-foreground">Rides go to</label>
			<RideTarget {bikes} bind:target />
		</div>
	{/if}
	{#if files.error !== null}
		<FormError message={files.error} />
	{/if}

	<p class="text-muted-foreground">
		Rides that are already here are skipped. We keep the numbers of each ride, not the track.
	</p>

	<section aria-labelledby="automatic">
		<h3 id="automatic" class="px-4 pb-2 text-small font-medium text-muted-foreground">Automatic</h3>
		<div class="segments"><IntervalsRow integration={intervals} /></div>
	</section>
</SidePane>
