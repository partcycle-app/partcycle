<!-- The Strava export could not be read, and why. -->
<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.js';
	import { exportError } from '#lib/imports/read-export.js';
	import type { StravaExport } from '#lib/imports/strava-export.svelte.js';

	let { strava }: { strava: StravaExport } = $props();

	const code = $derived(strava.current?.error ?? '');

	const errors: Record<string, string> = {
		upload_lost: 'The upload got lost on our side. Please upload it again.',
		internal: 'Reading the export failed on our side.'
	};
</script>

<section role="alert" class="flex flex-col gap-1 rounded-xl bg-card px-4 py-4">
	<h2 class="text-lead font-semibold text-destructive">The Strava export could not be read</h2>
	<p class="text-muted-foreground">
		{exportError(code) ?? errors[code] ?? 'Something went wrong.'}
	</p>
	<Button variant="tonal" onclick={() => strava.discard()} class="mt-2 w-fit">Dismiss</Button>
</section>
