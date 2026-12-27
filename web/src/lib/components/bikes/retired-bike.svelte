<!-- Says that a bike is retired, with the way back. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { ArrowCounterClockwiseIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { showDone } from '#lib/components/service/done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { formatShortDate } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';

	let { bike, retiredAt }: { bike: components['schemas']['Bike']; retiredAt: string } = $props();

	const restoring = new Saving();

	async function restore(): Promise<void> {
		await restoring.run(async () => {
			const answer = await ask(
				api.POST('/v1/bikes/{id}/restore', { params: { path: { id: bike.id } } })
			);
			if (!answer.ok) {
				return answer.message;
			}
			await refreshAll();
			showDone({ message: `${answer.data.name} is back` });
			return null;
		});
	}
</script>

<div class="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-xl bg-card px-4 py-3.5">
	<p class="min-w-48 flex-1">
		Retired {formatShortDate(new Date(retiredAt), new Date())}. Its rides and distance stay.
	</p>
	<Button variant="tonal" loading={restoring.busy} onclick={() => void restore()}>
		<ArrowCounterClockwiseIcon aria-hidden="true" />Bring back
	</Button>
</div>
{#if restoring.failure !== null}
	<FormError message={restoring.failure} />
{/if}
