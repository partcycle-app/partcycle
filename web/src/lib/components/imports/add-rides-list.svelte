<!-- The ways to add rides on a phone, one row each. -->
<script lang="ts">
	import { BicycleIcon, CaretRightIcon, PathIcon, UploadSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import type { FileUpload, UploadTarget } from '#lib/imports/file-upload.svelte.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import ExportSize from './export-size.svelte';
	import IntervalsRow from './intervals-row.svelte';
	import RideTarget from './ride-target.svelte';

	let {
		bikes,
		files,
		strava,
		target = $bindable(),
		choose,
		chooseExport,
		intervals
	}: {
		/** Without the retired ones. */
		bikes: components['schemas']['Bike'][];
		files: FileUpload;
		strava: StravaExport;
		target: UploadTarget;
		/** Opens the file dialog for rides. */
		choose: () => void;
		/** Opens the one for the Strava export. */
		chooseExport: () => void;
		intervals: components['schemas']['Integration'] | null;
	} = $props();
</script>

<section aria-labelledby="add-rides">
	<h2 id="add-rides" class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
		Add rides
	</h2>
	<div class="segments">
		<button
			type="button"
			onclick={chooseExport}
			disabled={!strava.free}
			class="flex items-center gap-3.5 px-4 py-2.5 text-left -outline-offset-2 hover:bg-raised disabled:opacity-50"
		>
			<UploadSimpleIcon size={24} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">Strava export (ZIP)</span>
				<span class="block text-small text-muted-foreground"> All past rides and bikes, once </span>
			</span>
			<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
		</button>
		<button
			type="button"
			onclick={choose}
			disabled={files.busy}
			class="flex items-center gap-3.5 px-4 py-2.5 text-left -outline-offset-2 hover:bg-raised"
		>
			<PathIcon size={24} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">FIT, GPX or TCX files</span>
				<span class="block text-small text-muted-foreground">
					{files.busy ? files.progress : 'Single rides from a device'}
				</span>
			</span>
			<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
		</button>
		{#if bikes.length > 0}
			<div class="flex items-center gap-3.5 px-4 py-2">
				<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
				<label for="ride-bike" class="flex-none font-medium">Rides go to</label>
				<RideTarget {bikes} bind:target />
			</div>
		{/if}
		<IntervalsRow integration={intervals} />
	</div>
	{#if files.error !== null}
		<div class="px-4 pt-2"><FormError message={files.error} /></div>
	{/if}
	<p class="px-4 pt-2 text-small text-muted-foreground">
		Get the export in Strava under “Download your account data”. Rides that are already here are
		skipped.
	</p>
	<div class="pt-2"><ExportSize maxSize={strava.maxSize} /></div>
</section>
