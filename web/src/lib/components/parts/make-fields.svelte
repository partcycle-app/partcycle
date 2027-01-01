<!--
	Brand and model of a part, two rows of a segmented list or two small fields
	side by side. Any text counts. The catalog suggests its brands, and the models
	of the one that was entered.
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
		look,
		offer = null,
		onbrand
	}: {
		make: Make;
		catalog: components['schemas']['CatalogItem'][];
		/** Only what there is of this type is suggested. */
		type: components['schemas']['ComponentType'];
		/** Of the bike it goes on, whose models come first; `null` if not known. */
		bikeType?: components['schemas']['BikeType'] | null;
		/** See `SuggestField`. */
		look?: 'row' | 'stacked' | 'inline';
		/** A make to suggest first, and what it is, e.g. "Same as rear tire". */
		offer?: { make: Make; label: string; note: string } | null;
		/** A brand, or `offer`, was picked. */
		onbrand?: () => void;
	} = $props();

	// No brand has a line break.
	const offered = '\n';

	function suggested(query: string): { id: string; label: string; note?: string }[] {
		const brands = suggestBrands(catalog, type, query).map((id) => ({ id, label: id }));
		return offer === null || query !== ''
			? brands
			: [{ id: offered, label: offer.label, note: offer.note }, ...brands];
	}

	function pickBrand(id: string): void {
		make = id === offered && offer !== null ? offer.make : withBrand(catalog, type, make.model, id);
		onbrand?.();
	}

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
	suggest={suggested}
	selected={make.brand}
	maxlength={60}
	{look}
	onpick={pickBrand}
/>
<SuggestField
	label="Model"
	bind:value={() => make.model, (model) => (make = { ...make, model })}
	suggest={(query: string) => suggestModels(catalog, type, make.brand, query, bikeType)}
	selected={findItem(catalog, type, make)?.id}
	maxlength={139}
	{look}
	onpick={pickModel}
/>
