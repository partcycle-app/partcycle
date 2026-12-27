<!-- A part in the pane next to a table or a log. -->
<script lang="ts">
	import type { PartView } from '#lib/parts/part-page.js';
	import { partNote } from '#lib/parts/part.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { OnAction } from './action-link.js';
	import PartManage from './part-manage.svelte';
	import PartPanelNow from './part-panel-now.svelte';
	import PartRecord from './part-record.svelte';

	let {
		view,
		units,
		now,
		titled,
		marked,
		editable,
		onselect,
		onremind,
		onaction
	}: {
		view: PartView;
		units: UnitSystem;
		now: Date;
		/** With a title of its own; below an entry of the log it says that it is about the part as it is now. */
		titled: boolean;
		/** Entry of the history to mark, by its id. */
		marked: string | null;
		/** Whether the part itself can be edited and deleted from here. */
		editable: boolean;
		/** Clicking a mounted part selects it instead of opening its page. */
		onselect?: (id: string) => void;
		/** Opens the form for a reminder of a mounted part in place. */
		onremind: (id: string) => void;
		onaction: OnAction;
	} = $props();

	const part = $derived(view.part);
</script>

<PartPanelNow {view} {units} {now} {titled} {onaction}>
	{#snippet header()}
		{#if titled}
			<header class="pr-12">
				<h2 id="detail-title" class="text-title font-semibold wrap-anywhere">{part.name}</h2>
				<p class="text-small text-muted-foreground">{partNote(part, view.bike, now)}</p>
			</header>
		{:else}
			<h3 class="-mb-2 px-4 text-small font-medium text-muted-foreground">{part.name} now</h3>
		{/if}
	{/snippet}
	<PartRecord {view} {units} {now} {marked} {onselect} {onremind} dense />
	{#if editable}
		<PartManage id={part.id} class="grid-cols-2" {onaction} />
	{/if}
</PartPanelNow>
