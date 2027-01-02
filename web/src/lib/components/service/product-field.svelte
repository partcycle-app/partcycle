<!-- What a service was done with, from the catalog: the wax of a chain, the sealant in a tire. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import type { ProductKind } from '#lib/service/products.js';
	import { sealantsOf } from '#lib/service/service.js';
	import ProductPicker from './product-picker.svelte';
	import WaxField from './wax-field.svelte';

	let {
		kind,
		catalog,
		usual,
		value = $bindable()
	}: {
		kind: ProductKind;
		/** The products for this kind of service; `null` while they load. */
		catalog: components['schemas']['CatalogItem'][] | null;
		/** Id of the one used before. */
		usual: string | undefined;
		/** Id of the chosen product, `undefined` for none. */
		value: string | undefined;
	} = $props();

	const sealants = $derived(kind === 'wax' ? [] : sealantsOf(catalog ?? []));
</script>

{#if kind === 'wax'}
	<WaxField {catalog} {usual} bind:value />
{:else if sealants.length > 0}
	<div class="flex flex-col gap-2">
		<p class="px-4 text-small font-medium text-muted-foreground">Which sealant?</p>
		<ProductPicker products={sealants} bind:value />
	</div>
{/if}
