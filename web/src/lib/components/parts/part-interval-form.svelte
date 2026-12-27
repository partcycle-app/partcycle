<!-- The user's own interval for a rule of a part, or their own limit for what is measured on it. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { showDone } from '#lib/components/service/done.js';
	import OwnIntervalForm from '#lib/components/service/own-interval-form.svelte';
	import OwnLimitForm from '#lib/components/service/own-limit-form.svelte';
	import type { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import type { PartView } from '#lib/parts/part-page.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { Done } from '#lib/shared/undo.js';

	let {
		view,
		interval,
		units,
		now
	}: { view: PartView; interval: PartInterval; units: UnitSystem; now: Date } = $props();

	async function saved(done: Done): Promise<void> {
		showDone(done);
		await refreshAll();
		interval.close();
	}
</script>

{#if interval.rule !== null}
	<OwnIntervalForm
		rule={interval.rule}
		types={view.types}
		{units}
		{now}
		ondone={(done: Done) => void saved(done)}
	/>
{:else if interval.wear !== null}
	<OwnLimitForm
		partId={view.part.id}
		wear={interval.wear}
		ridden={view.part.usage.distance}
		{units}
		{now}
		ondone={(done: Done) => void saved(done)}
	/>
{/if}
