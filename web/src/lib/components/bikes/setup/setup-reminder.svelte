<!-- The page for one reminder in the setup of a bike on a phone, in place of what it was opened from. -->
<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import ReminderForm from '#lib/components/service/reminder-form.svelte';
	import type { Reminder, ReminderHeader } from '#lib/service/reminder.js';
	import type { ReminderTarget } from '#lib/bikes/setup-reminding.svelte.js';

	let {
		setup,
		target,
		header,
		onclose
	}: {
		setup: BikeSetup;
		/** Fixed: another one needs a page of its own (`{#key}`). */
		target: ReminderTarget;
		/** Title of the page, with the way back. */
		header: Snippet<[ReminderHeader]>;
		onclose: () => void;
	} = $props();

	const { part, changing } = $derived(target);
	const label = $derived(changing === null ? 'Add reminder' : 'Change reminder');

	let element: HTMLElement | undefined = $state();

	onMount(() => {
		// The keyboard goes on here, and the page starts at its top.
		element?.focus({ preventScroll: true });
		window.scrollTo({ top: 0 });
	});

	function save(reminder: Reminder): null {
		setup.remind(part, reminder, changing);
		onclose();
		return null;
	}
</script>

<svelte:window
	onkeydowncapture={(event: KeyboardEvent) => {
		if (event.key === 'Escape') {
			event.preventDefault();
			onclose();
		}
	}}
/>

<div bind:this={element} tabindex="-1" class="flex flex-col gap-4 outline-none">
	{@render header({ title: label, note: part.name, back: onclose })}
	<ReminderForm
		kinds={setup.kindsFor(part, changing)}
		templates={setup.templatesFor(part)}
		types={setup.types}
		units={setup.units}
		start={changing === null ? null : $state.snapshot(changing.reminder)}
		{label}
		{save}
	/>
</div>
