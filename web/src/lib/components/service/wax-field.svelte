<!--
	Which wax a chain was waxed with: hot or drip, as they last differently, and
	the product from the catalog.
-->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import { waxesOf, waxFormOf, type WaxForm } from '#lib/service/service.js';
	import Chips from '#lib/components/ui/chips.svelte';
	import ProductPicker from './product-picker.svelte';

	let {
		catalog,
		usual,
		value = $bindable()
	}: {
		/** The lubricants of the catalog; `null` while they load. */
		catalog: components['schemas']['CatalogItem'][] | null;
		/** Id of the wax to return to with its form. */
		usual: string | undefined;
		/** Id of the chosen wax, `undefined` for none. */
		value: string | undefined;
	} = $props();

	function formOf(id: string | undefined): WaxForm | '' {
		return waxFormOf(catalog?.find((item) => item.id === id)) ?? '';
	}

	const form = $derived(formOf(value));
	const products = $derived(form === '' ? [] : waxesOf(catalog ?? [], form));

	function choose(chosen: WaxForm | ''): void {
		if (chosen === '' || chosen === form) {
			return;
		}
		// Back on the form of the usual one, that product; else any other.
		value = formOf(usual) === chosen ? usual : waxesOf(catalog ?? [], chosen)[0]?.id;
	}
</script>

<div class="flex flex-col gap-2">
	<p class="px-4 text-small font-medium text-muted-foreground">Which wax?</p>
	<Chips
		label="Which wax"
		options={[
			{ value: 'hot_wax' as const, label: 'Hot wax', disabled: catalog === null },
			{ value: 'drip_wax' as const, label: 'Drip wax', disabled: catalog === null }
		]}
		bind:value={() => form, choose}
	/>
	{#if catalog === null && value !== undefined}
		<!-- Keeps the place of the field below. -->
		<div class="h-touch rounded-lg bg-raised desktop:h-dense"></div>
	{:else if products.length > 0}
		{#key form}<ProductPicker {products} bind:value />{/key}
	{/if}
</div>
