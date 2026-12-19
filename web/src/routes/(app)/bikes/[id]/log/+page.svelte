<script lang="ts">
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{data.bike.name} · Log</title>
</svelte:head>

<!-- Waits for a bike-wide log endpoint (services, measurements, mounts of the whole tree). -->
<div class="rounded-lg border border-dashed p-6 text-center text-muted-foreground">
	The log of services and part swaps is coming soon. Until then, each part's page shows its history.
</div>
