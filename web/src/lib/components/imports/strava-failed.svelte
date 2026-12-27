<!-- The Strava export could not be read, and why. -->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';

	let { strava }: { strava: StravaExport } = $props();

	const errors: Record<string, string> = {
		not_a_zip: 'That file is not a ZIP. Upload the export as Strava sent it.',
		no_activities_csv: 'The ZIP has no activities.csv. Is it the export from Strava?',
		unknown_csv_layout: 'We could not read this export’s activities.csv.',
		export_too_large: 'The export holds more rides or files than we can read.',
		upload_lost: 'The upload got lost on our side. Please upload it again.',
		internal: 'Reading the export failed on our side.'
	};
</script>

<section role="alert" class="flex flex-col gap-1 rounded-xl bg-card px-4 py-4">
	<h2 class="text-lead font-semibold text-destructive">The Strava export could not be read</h2>
	<p class="text-muted-foreground">
		{errors[strava.current?.error ?? ''] ?? 'Something went wrong.'}
	</p>
	<Button variant="tonal" onclick={() => strava.discard()} class="mt-2 w-fit">Dismiss</Button>
</section>
