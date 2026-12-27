<!-- The pane next to the wide page of a part: only what comes up and what can be done, as the page shows the rest. -->
<script lang="ts">
	import type { PartView } from '#lib/parts/part-page.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { OnAction } from './action-link.js';
	import PartPanelNow from './part-panel-now.svelte';

	let {
		view,
		units,
		now,
		onaction
	}: { view: PartView; units: UnitSystem; now: Date; onaction: OnAction } = $props();

	const serviceable = $derived(view.part.serviceable && (view.part.retired_at ?? null) === null);
</script>

<PartPanelNow {view} {units} {now} {onaction}>
	{#snippet header()}
		<h2 id="detail-title" class="text-title leading-tight font-semibold">
			{serviceable ? 'Service' : 'Actions'}
		</h2>
	{/snippet}
</PartPanelNow>
