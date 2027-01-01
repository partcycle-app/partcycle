<!-- How far the Strava export is: read on this device, or uploaded and read by the server. -->
<script lang="ts">
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import { formatCount } from '#lib/shared/format.js';

	let { strava }: { strava: StravaExport } = $props();

	const server = $derived(strava.current?.progress);
	const done = $derived(strava.reading?.done ?? server?.files_done ?? 0);
	const total = $derived(strava.reading?.total ?? server?.files_total ?? 0);
	const share = $derived.by(() => {
		const part = strava.uploaded ?? (total === 0 ? 0 : done / total);
		return Math.floor(part * 100);
	});
</script>

<section class="flex flex-col gap-3 rounded-xl bg-card px-4 py-4.5" aria-label="Strava export">
	<div class="flex items-baseline gap-3 text-lead font-semibold">
		<h2 class="flex-1">
			{strava.uploaded !== null ? 'Uploading Strava export' : 'Reading Strava export'}
		</h2>
		<span>{share} %</span>
	</div>
	<svg
		role="progressbar"
		aria-valuemin={0}
		aria-valuemax={100}
		aria-valuenow={share}
		aria-label="Strava export"
		viewBox="0 0 100 2"
		preserveAspectRatio="none"
		class="h-2 w-full overflow-hidden rounded-full"
	>
		<rect width="100" height="2" class="fill-track" />
		<rect width={share} height="2" class="fill-foreground" />
	</svg>
	<p class="text-small text-muted-foreground">
		{#if strava.uploaded !== null}
			Keep this page open until the upload is done.
		{:else}
			{total > 0 ? `${formatCount(done)} of ${formatCount(total)} files.` : 'Unpacking.'}
			{strava.reading !== null
				? 'Keep this page open until it is done.'
				: 'You can leave and come back.'}
		{/if}
	</p>
</section>
