<!--
  What comes up on a part and what can be done with it, in a pane. The form
  for an interval or a reminder takes the place of all of it.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import BackHeader from '#lib/components/ui/back-header.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import { PartReminding } from '#lib/parts/part-reminding.svelte.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { OnAction } from './action-link.js';
	import PartActions from './part-actions.svelte';
	import PartReminderForm from './part-reminder-form.svelte';
	import PartRules from './part-rules.svelte';

	let {
		view,
		units,
		now,
		titled = true,
		onaction,
		header,
		children
	}: {
		view: PartView;
		units: UnitSystem;
		now: Date;
		/** Whether its title is the one of the pane. */
		titled?: boolean;
		onaction: OnAction;
		header: Snippet;
		/** Below the actions. */
		children?: Snippet;
	} = $props();

	const reminding = new PartReminding(() => view);
</script>

{#if reminding.heading !== null}
	<BackHeader
		id={titled ? 'detail-title' : undefined}
		title={reminding.heading.title}
		note={reminding.heading.subtitle}
		back={() => {
			reminding.close();
		}}
		class="pr-12"
	/>
	<PartReminderForm {view} {reminding} {units} {now} />
{:else}
	{@render header()}
	<PartRules {view} {reminding} {units} {now} {onaction} dense />
	<PartActions {view} {onaction} dense />
	{@render children?.()}
{/if}
