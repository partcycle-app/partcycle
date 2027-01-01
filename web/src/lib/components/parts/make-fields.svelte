<!--
	Brand and model of a part, two rows of a segmented list. Any text counts. The
	catalog suggests its brands, and the models of the one that was entered.
-->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import SuggestField from '#lib/components/ui/suggest-field.svelte';
	import {
		findItem,
		makeOfItem,
		suggestBrands,
		suggestModels,
		withBrand,
		type Make
	} from '#lib/parts/make.js';

	let {
		make = $bindable(),
		catalog,
		type,
		bikeType = null,
		stacked = false
	}: {
		make: Make;
		catalog: components['schemas']['CatalogItem'][];
		/** Only what there is of this type is suggested. */
		type: components['schemas']['ComponentType'];
		/** Of the bike it goes on, whose models come first; `null` if not known. */
		bikeType?: components['schemas']['BikeType'] | null;
		/** The labels above the text instead of beside it. */
		stacked?: boolean;
	} = $props();

	function pickModel(id: string): void {
		const item = catalog.find((entry) => entry.id === id);
		if (item !== undefined) {
			make = makeOfItem(item);
		}
	}
</script>

<!-- Both fit into the name of the part, with the gap between them. -->
<SuggestField
	label="Brand"
	bind:value={() => make.brand, (brand) => (make = { ...make, brand })}
	suggest={(query: string) =>
		suggestBrands(catalog, type, query).map((brand) => ({ id: brand, label: brand }))}
	selected={make.brand}
	maxlength={60}
	{stacked}
	onpick={(brand: string) => (make = withBrand(catalog, type, make.model, brand))}
/>
<SuggestField
	label="Model"
	bind:value={() => make.model, (model) => (make = { ...make, model })}
	suggest={(query: string) => suggestModels(catalog, type, make.brand, query, bikeType)}
	selected={findItem(catalog, type, make)?.id}
	maxlength={139}
	{stacked}
	onpick={pickModel}
/>
