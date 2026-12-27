<!-- Row of a segmented list that downloads all data of the user. -->
<script lang="ts">
	import { DownloadSimpleIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { delayed, Ring } from '#lib/components/loading/index.js';
	import { toDayInput } from '#lib/shared/day.js';
	import { Saving } from '#lib/shared/saving.svelte.js';

	const loading = new Saving();
	const ring = delayed(() => loading.busy);

	// Not a plain link to the API: if it fails, the browser would leave the app
	// for a page of JSON.
	async function download(): Promise<void> {
		await loading.run(async () => {
			const answer = await ask(api.GET('/v1/users/me/export', { parseAs: 'blob' }));
			if (!answer.ok) {
				return answer.message;
			}
			save(answer.data);
			return null;
		});
	}

	function save(file: Blob): void {
		const link = document.createElement('a');
		link.href = URL.createObjectURL(file);
		link.download = `partcycle-export-${toDayInput(new Date())}.zip`;
		link.click();
		// Safari still reads it after the click.
		setTimeout(() => {
			URL.revokeObjectURL(link.href);
		}, 60_000);
	}
</script>

<div>
	<button
		type="button"
		onclick={download}
		aria-busy={loading.busy}
		class="flex w-full items-center gap-3.5 px-4 py-2 text-left -outline-offset-2 hover:bg-raised desktop:min-h-row-dense!"
	>
		{#if ring.current}
			<Ring class="mx-0.5" />
		{:else}
			<DownloadSimpleIcon size={24} aria-hidden="true" class="flex-none" />
		{/if}
		<span class="min-w-0 flex-1">
			<span class="block font-medium">Export my data</span>
			<span class="block text-small text-muted-foreground">A ZIP with JSON and CSV files</span>
		</span>
	</button>
	{#if loading.failure !== null}
		<div class="px-4 pb-3"><FormError message={loading.failure} /></div>
	{/if}
</div>
