<!-- The form for logging a service, swapping, unmounting, mounting, retiring, deleting, editing or a reminder, in a sheet or a pane. -->
<script lang="ts">
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { AddForm } from '#lib/parts/part-action.js';
	import type { PartFormData } from '#lib/parts/part-forms.js';
	import type { Logged } from '#lib/service/chain-condition.js';
	import DeleteSheet from './delete-sheet.svelte';
	import EditSheet from './edit-sheet.svelte';
	import MountSheet from './mount-sheet.svelte';
	import RemindSheet from './remind-sheet.svelte';
	import RetireSheet from './retire-sheet.svelte';
	import ServiceSheet from '#lib/components/service/service-sheet.svelte';
	import SwapSheet from './swap-sheet.svelte';
	import UnmountSheet from './unmount-sheet.svelte';

	let {
		data,
		units,
		ondone,
		onswap,
		onadd,
		onretire
	}: {
		data: PartFormData;
		units: UnitSystem;
		ondone: (done: Logged) => void;
		/** "Swap instead" on the unmount form; without it that opens the swap sheet. */
		onswap?: () => void;
		/** "Add a new …" on the swap form; without it that opens the page for it. */
		onadd?: (form: AddForm) => void;
		/** "Retire instead" on the delete form; without it that opens the sheet for it. */
		onretire?: () => void;
	} = $props();

	const mounted = $derived(data.subject.mount !== null);
</script>

{#if data.action === 'service'}
	<ServiceSheet
		subject={{ ...data.subject, mounted }}
		componentType={data.componentType}
		rules={data.rules}
		stock={data.stock}
		products={data.products}
		requested={data.kind}
		pushBack={data.pushBack}
		{units}
		{ondone}
	/>
{:else if data.action === 'swap'}
	<SwapSheet subject={data.subject} stock={data.stock} {units} {ondone} {onadd} />
{:else if data.action === 'mount'}
	<MountSheet subject={data.subject} places={data.places} {units} {ondone} />
{:else if data.action === 'retire'}
	<RetireSheet subject={data.subject} children={data.children} {ondone} />
{:else if data.action === 'delete'}
	<DeleteSheet
		subject={data.subject}
		children={data.children}
		used={data.used}
		retired={data.retired}
		{ondone}
		{onretire}
	/>
{:else if data.action === 'edit'}
	<EditSheet
		subject={data.subject}
		edit={data.edit}
		rules={data.rules}
		bikeName={data.bike?.name ?? null}
		bikeType={data.bike?.type ?? null}
		{units}
		{ondone}
	/>
{:else if data.action === 'remind'}
	<RemindSheet
		id={data.subject.id}
		kinds={data.kinds}
		templates={data.templates}
		types={data.types}
		requested={data.kind}
		{units}
		{ondone}
	/>
{:else}
	<UnmountSheet
		subject={data.subject}
		bikeName={data.bike?.name ?? null}
		children={data.children}
		{ondone}
		{onswap}
	/>
{/if}
