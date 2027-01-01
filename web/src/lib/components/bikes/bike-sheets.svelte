<!-- The forms of a bike's menu, one at a time. -->
<script lang="ts">
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { showDone } from '#lib/components/service/done.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { movePane } from '#lib/shared/transition.js';
	import type { Done } from '#lib/shared/undo.js';
	import type { BikeSheet } from './bike-sheet.js';
	import DeleteBikeSheet from './delete-bike-sheet.svelte';
	import EditBikeSheet from './edit-bike-sheet.svelte';
	import RetireBikeSheet from './retire-bike-sheet.svelte';

	let {
		bike,
		units,
		open = $bindable()
	}: {
		bike: components['schemas']['BikeDetail'];
		units: UnitSystem;
		open: BikeSheet | null;
	} = $props();

	function close(): void {
		movePane(() => (open = null));
	}

	async function saved(done: Done): Promise<void> {
		await refreshAll();
		close();
		showDone(done);
	}

	async function deleted(): Promise<void> {
		const { name } = bike;
		await goto(resolve('/(app)'), { replace: true });
		showDone({ message: `Deleted ${name}` });
	}
</script>

{#if open === 'edit'}
	<EditBikeSheet {bike} ondone={saved} onclose={close} />
{:else if open === 'retire'}
	<RetireBikeSheet {bike} ondone={saved} onclose={close} />
{:else if open === 'delete'}
	<DeleteBikeSheet
		{bike}
		{units}
		ondone={() => void deleted()}
		onretire={() => (open = 'retire')}
		onclose={close}
	/>
{/if}
