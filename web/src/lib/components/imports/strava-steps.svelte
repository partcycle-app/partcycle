<!-- How to get the export from Strava. -->
<script lang="ts">
	import ExportSize from './export-size.svelte';

	let {
		maxSize
	}: {
		/** "1 GB", `null` if not known. */
		maxSize: string | null;
	} = $props();

	const steps = [
		'In Strava’s settings on the web, open “My Account” and then “Download or Delete Your Account”.',
		'Request your archive. Strava sends the link by email, often after a few hours.',
		'Drop the ZIP on this page as it is.'
	];
</script>

<section aria-labelledby="strava-steps">
	<h2 id="strava-steps" class="px-4 text-lead font-semibold">Bring your Strava history</h2>
	<p class="px-4 pb-3 text-small text-muted-foreground">
		Once, with all past rides. You choose where the rides of each bike go.
	</p>
	<ol class="segments text-small">
		{#each steps as step, i (step)}
			<li class="flex min-h-row-dense! items-center gap-4 px-4 py-2.5">
				<span class="w-4 flex-none text-center font-semibold" aria-hidden="true">{i + 1}</span>
				{step}
			</li>
		{/each}
	</ol>
	<div class="pt-3"><ExportSize {maxSize} /></div>
</section>
