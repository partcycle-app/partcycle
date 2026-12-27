<!--
	Picks a product from a long list. The field shows the chosen one; tapped, it
	is the search field, with what fits in a list below. A tap there closes it.
-->
<script lang="ts">
	import { CaretDownIcon, MagnifyingGlassIcon } from 'phosphor-svelte';
	import OptionList from '#lib/components/ui/option-list.svelte';
	import { optionId } from '#lib/components/ui/option-list.js';
	import { findProducts, type Product } from '#lib/service/service.js';

	let {
		products,
		value = $bindable()
	}: {
		products: Product[];
		/** Id of the chosen product. */
		value: string | undefined;
	} = $props();

	const id = $props.id();
	const listId = `${id}-list`;
	let open = $state(false);
	let query = $state('');
	/** Index of the result that Enter picks; the focus stays in the field. */
	let active = $state(0);
	let field: HTMLInputElement | undefined = $state();

	const chosen = $derived(products.find((p) => p.id === value)?.label ?? '');
	const found = $derived(findProducts(products, query));

	function show(): void {
		if (!open) {
			open = true;
			query = '';
			active = Math.max(
				0,
				products.findIndex((p) => p.id === value)
			);
		}
	}

	function search(text: string): void {
		open = true;
		query = text;
		active = 0;
	}

	function pick(product: string | undefined): void {
		value = product ?? value;
		open = false;
	}

	function keydown(event: KeyboardEvent): void {
		if (event.ctrlKey || event.metaKey || event.isComposing) {
			return;
		}
		if (event.key === 'Escape' && open) {
			// Closes the list, not the sheet around it.
			event.preventDefault();
			event.stopPropagation();
			open = false;
		} else if (event.key === 'Enter') {
			// Does not send the form.
			event.preventDefault();
			if (open) {
				pick(found[active]?.id);
			} else {
				show();
			}
		} else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			if (open) {
				const step = event.key === 'ArrowDown' ? 1 : -1;
				active = Math.min(Math.max(active + step, 0), found.length - 1);
			} else {
				show();
			}
		}
	}
</script>

<div class="relative">
	<label
		class="flex h-touch items-center gap-3 rounded-lg bg-raised px-4 outline-ring focus-within:outline-2 hover:bg-selected desktop:h-dense desktop:px-3 desktop:text-small"
	>
		{#if open}
			<MagnifyingGlassIcon size={18} aria-hidden="true" class="flex-none" />
		{/if}
		<input
			bind:this={field}
			bind:value={() => (open ? query : chosen), search}
			type="text"
			role="combobox"
			aria-label="Product"
			aria-expanded={open}
			aria-controls={listId}
			aria-autocomplete="list"
			aria-activedescendant={open ? optionId(listId, active) : undefined}
			placeholder={open ? 'Search brand or product' : 'Choose the product'}
			autocomplete="off"
			autocorrect="off"
			spellcheck="false"
			enterkeyhint="done"
			onclick={show}
			onfocus={() => field?.select()}
			onblur={() => (open = false)}
			onkeydown={keydown}
			class="min-w-0 flex-1 cursor-pointer truncate bg-transparent font-medium outline-none placeholder:font-normal placeholder:text-muted-foreground focus:cursor-text"
		/>
		<CaretDownIcon size={16} weight="bold" aria-hidden="true" class="flex-none" />
	</label>

	<OptionList
		id={listId}
		label="Products"
		options={found}
		selected={value}
		{active}
		{open}
		onpick={(product: string) => {
			pick(product);
			// Puts the keyboard of a phone away.
			field?.blur();
		}}
	/>
</div>
