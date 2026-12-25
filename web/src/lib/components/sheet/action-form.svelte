<!-- The form for logging a service, swapping, unmounting or mounting, in a sheet or a pane. -->
<script lang="ts">
	import type { UnitSystem } from '#lib/format.js';
	import type { AddForm, PartActionData } from '#lib/part-action.js';
	import type { Done } from '#lib/service.js';
	import MountSheet from './mount-sheet.svelte';
	import ServiceSheet from './service-sheet.svelte';
	import SwapSheet from './swap-sheet.svelte';
	import UnmountSheet from './unmount-sheet.svelte';

	let {
		data,
		units,
		ondone,
		onswap,
		onadd
	}: {
		data: PartActionData;
		units: UnitSystem;
		ondone: (done: Done) => void;
		/** "Swap instead" on the unmount form; without it that opens the swap sheet. */
		onswap?: () => void;
		/** "Add a new …" on the swap form; without it that opens the page for it. */
		onadd?: (form: AddForm) => void;
	} = $props();

	const mounted = $derived(data.subject.mount !== null);
</script>

{#if data.action === 'service'}
	<ServiceSheet
		subject={{ ...data.subject, mounted }}
		componentType={data.componentType}
		rules={data.rules}
		stock={data.stock}
		waxes={data.waxes}
		requested={data.kind}
		pushBack={data.pushBack}
		{units}
		{ondone}
	/>
{:else if data.action === 'swap'}
	<SwapSheet subject={data.subject} stock={data.stock} {units} {ondone} {onadd} />
{:else if data.action === 'mount'}
	<MountSheet subject={data.subject} places={data.places} {units} {ondone} />
{:else}
	<UnmountSheet
		subject={data.subject}
		bikeName={data.bike?.name ?? null}
		children={data.children}
		{ondone}
		{onswap}
	/>
{/if}
