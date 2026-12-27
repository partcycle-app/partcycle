<!--
  What comes up on a part and what can be done with it, in a pane. The form
  for an interval takes the place of all of it.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import BackHeader from '#lib/components/ui/back-header.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { OnAction } from './action-link.js';
	import PartActions from './part-actions.svelte';
	import PartIntervalForm from './part-interval-form.svelte';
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

	const interval = new PartInterval(() => view);
</script>

{#if interval.heading !== null}
	<BackHeader
		id={titled ? 'detail-title' : undefined}
		title={interval.heading.title}
		note={interval.heading.subtitle}
		back={() => {
			interval.close();
		}}
		class="pr-12"
	/>
	<PartIntervalForm {view} {interval} {units} {now} />
{:else}
	{@render header()}
	<PartRules {view} {interval} {units} {now} {onaction} dense />
	<PartActions {view} {onaction} dense />
	{@render children?.()}
{/if}
