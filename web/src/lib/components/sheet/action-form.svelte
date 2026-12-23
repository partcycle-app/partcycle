<!-- The form for logging a service, swapping or unmounting, in a sheet or a pane. -->
<script lang="ts">
	import type { UnitSystem } from '#lib/format.js';
	import type { PartActionData } from '#lib/part-action.js';
	import type { Done } from '#lib/service.js';
	import ServiceSheet from './service-sheet.svelte';
	import SwapSheet from './swap-sheet.svelte';
	import UnmountSheet from './unmount-sheet.svelte';

	let {
		data,
		units,
		ondone,
		onswap
	}: {
		data: PartActionData;
		units: UnitSystem;
		ondone: (done: Done) => void;
		/** "Swap instead" on the unmount form; without it that opens the swap sheet. */
		onswap?: () => void;
	} = $props();

	const mounted = $derived(data.subject.mount !== null);
</script>

{#if data.action === 'service'}
	<ServiceSheet
		subject={{ ...data.subject, mounted }}
		componentType={data.componentType}
		rules={data.rules}
		stock={data.stock}
		requested={data.kind}
		{units}
		{ondone}
	/>
{:else if data.action === 'swap'}
	<SwapSheet subject={{ ...data.subject, mounted }} stock={data.stock} {units} {ondone} />
{:else}
	<UnmountSheet
		subject={data.subject}
		bikeName={data.bike?.name ?? null}
		children={data.children}
		{ondone}
		{onswap}
	/>
{/if}
