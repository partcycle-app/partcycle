<!--
	Picks a product from a long list: shows the chosen one, opened a search field
	with the list below. It stays in the form's flow, so nothing covers the sheet.
-->
<script lang="ts">
	import { CaretDownIcon, CheckIcon, MagnifyingGlassIcon } from 'phosphor-svelte';
	import { tick } from 'svelte';
	import { findProducts, type Product } from '#lib/service.js';
	import { cn } from '#lib/utils.js';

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
	let toggle: HTMLButtonElement | undefined = $state();
	let search: HTMLInputElement | undefined = $state();

	const chosen = $derived(products.find((p) => p.id === value));
	const found = $derived(findProducts(products, query));

	async function show(): Promise<void> {
		open = !open;
		query = '';
		await tick();
		search?.focus();
	}

	function close(): void {
		open = false;
		toggle?.focus();
	}

	function pick(product: Product | undefined): void {
		if (product !== undefined) {
			value = product.id;
			close();
		}
	}

	function keydown(event: KeyboardEvent): void {
		if (event.key === 'Escape') {
			// Closes the list, not the sheet around it.
			event.preventDefault();
			event.stopPropagation();
			close();
		} else if (event.key === 'Enter' && event.target === search) {
			// Does not send the form.
			event.preventDefault();
			if (query.trim() !== '') {
				pick(found[0]);
			}
		}
	}
</script>

<button
	bind:this={toggle}
	type="button"
	aria-expanded={open}
	aria-controls={`${id}-list`}
	aria-label={`Product: ${chosen?.label ?? 'not chosen'}`}
	onclick={show}
	class="flex h-touch w-full items-center gap-3 rounded-lg bg-raised px-4 text-left font-medium hover:bg-selected desktop:h-dense desktop:px-3 desktop:text-small"
>
	<span class="min-w-0 flex-1 truncate">{chosen?.label ?? 'Choose the product'}</span>
	<CaretDownIcon
		size={16}
		weight="bold"
		aria-hidden="true"
		class={cn('flex-none', open && 'rotate-180')}
	/>
</button>

{#if open}
	<div id={`${id}-list`} class="flex flex-col gap-2">
		<label
			class="flex h-touch items-center gap-3 rounded-full bg-card px-4 text-muted-foreground outline-ring focus-within:outline-2"
		>
			<MagnifyingGlassIcon size={20} aria-hidden="true" class="flex-none" />
			<input
				bind:this={search}
				bind:value={query}
				onkeydown={keydown}
				type="search"
				aria-label="Search brand or product"
				placeholder="Search brand or product"
				autocomplete="off"
				class="min-w-0 flex-1 bg-transparent text-foreground outline-none placeholder:text-muted-foreground"
			/>
		</label>
		<ul class="segments max-h-72 scroll-area overflow-y-auto" aria-label="Products">
			{#each found as product (product.id)}
				<li class="grid overflow-hidden">
					<button
						type="button"
						aria-pressed={product.id === value}
						onkeydown={keydown}
						onclick={() => {
							pick(product);
						}}
						class="flex items-center gap-3 px-4 py-2 text-left font-medium -outline-offset-2 hover:bg-raised"
					>
						<span class="min-w-0 flex-1 wrap-anywhere">{product.label}</span>
						{#if product.id === value}
							<CheckIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
						{/if}
					</button>
				</li>
			{/each}
		</ul>
	</div>
{/if}
