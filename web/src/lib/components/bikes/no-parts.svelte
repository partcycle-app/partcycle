<!-- In place of the parts of a bike without any: a bike in use can get the usual ones. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { PlusIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let { bike }: { bike: { id: string; retired_at?: string | null } } = $props();
</script>

{#if (bike.retired_at ?? null) === null}
	<div class="flex flex-col items-start gap-4 rounded-xl bg-card px-4 py-5">
		<p class="text-muted-foreground">
			No parts on this bike yet. Add the usual ones in one go, or one by one below.
		</p>
		<Button href={resolve('/(app)/bikes/[id]/setup', { id: bike.id })}>
			<PlusIcon aria-hidden="true" />Add the usual parts
		</Button>
	</div>
{:else}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No parts on this bike any more.</p>
{/if}
