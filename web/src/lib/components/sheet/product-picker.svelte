<!--
	Picks a product from a long list. The field shows the chosen one; tapped, it
	is the search field, with what fits in a list below. A tap there closes it.
-->
<script lang="ts">
	import { CaretDownIcon, CheckIcon, MagnifyingGlassIcon } from 'phosphor-svelte';
	import { tick } from 'svelte';
	import { findProducts, type Product } from '#lib/service.js';

	let {
		products,
		value = $bindable()
	}: {
		products: Product[];
		/** Id of the chosen product. */
		value: string | undefined;
	} = $props();

	const id = $props.id();
	let open = $state(false);
	let query = $state('');
	/** Index of the result that Enter picks; the focus stays in the field. */
	let active = $state(0);
	let field: HTMLInputElement | undefined = $state();
	let list: HTMLDivElement | undefined = $state();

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
			void reveal();
		}
	}

	function search(text: string): void {
		open = true;
		query = text;
		active = 0;
	}

	function pick(product: Product | undefined): void {
		value = product?.id ?? value;
		open = false;
	}

	async function reveal(): Promise<void> {
		await tick();
		list?.children[active]?.scrollIntoView({ block: 'nearest' });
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
				pick(found[active]);
			} else {
				show();
			}
		} else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			if (open) {
				const step = event.key === 'ArrowDown' ? 1 : -1;
				active = Math.min(Math.max(active + step, 0), found.length - 1);
				void reveal();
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
			aria-controls={`${id}-list`}
			aria-autocomplete="list"
			aria-activedescendant={open ? `${id}-${String(active)}` : undefined}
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

	<div
		bind:this={list}
		id={`${id}-list`}
		role="listbox"
		aria-label="Products"
		tabindex="-1"
		hidden={!open}
		onmousedown={(event) => {
			// The field keeps the focus, or the list would close before the tap counts.
			event.preventDefault();
		}}
		class="absolute inset-x-0 top-full z-10 mt-1 max-h-72 scroll-area overflow-y-auto rounded-lg bg-popover p-1.5 text-popover-foreground shadow-lg"
	>
		{#each found as product, i (product.id)}
			<button
				type="button"
				role="option"
				id={`${id}-${String(i)}`}
				tabindex="-1"
				aria-selected={product.id === value}
				data-active={i === active || undefined}
				onclick={() => {
					pick(product);
					// Puts the keyboard of a phone away.
					field?.blur();
				}}
				class="flex min-h-touch w-full items-center gap-3 rounded-md px-3 py-2 text-left font-medium hover:bg-selected data-active:bg-selected desktop:min-h-dense desktop:text-small"
			>
				<span class="min-w-0 flex-1 wrap-anywhere">{product.label}</span>
				{#if product.id === value}
					<CheckIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
				{/if}
			</button>
		{/each}
	</div>
</div>
