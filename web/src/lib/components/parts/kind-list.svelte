<!-- First step of a new part: its kind, or a model from the catalog that says it. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretRightIcon, MagnifyingGlassIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { itemName, makeOfItem, type Make } from '#lib/parts/make.js';
	import { findKind, kindGroups, searchItems, type PartKind } from '#lib/parts/mounting.js';

	let { catalog }: { catalog: components['schemas']['CatalogItem'][] } = $props();

	let query = $state('');
	const searching = $derived(query.trim() !== '');
	/** More than fit on a screen do not help; another word narrows them down. */
	const found = $derived(searching ? searchItems(catalog, query).slice(0, 30) : []);

	function href(kind: PartKind, make?: Make): string {
		const search = new URLSearchParams({
			type: kind.type,
			...(kind.subtype === null ? {} : { subtype: kind.subtype }),
			...make
		});
		return `${resolve('/(app)/parts/new')}?${search.toString()}`;
	}
</script>

{#snippet line(kind: PartKind, title: string, note?: string, make?: Make)}
	<li class="grid overflow-hidden">
		<!-- eslint-disable svelte/no-navigation-without-resolve -- href() resolve()s the path -->
		<a
			href={href(kind, make)}
			class="flex min-h-14 items-center gap-3.5 px-4 py-2 -outline-offset-2 hover:bg-raised"
		>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
			<PartIcon type={kind.type} />
			<span class="min-w-0 flex-1">
				<span class="block font-medium wrap-anywhere">{title}</span>
				{#if note !== undefined}
					<span class="block text-small text-muted-foreground">{note}</span>
				{/if}
			</span>
			<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
		</a>
	</li>
{/snippet}

<label
	class="flex h-14 items-center gap-3 rounded-full bg-card px-4 text-muted-foreground outline-ring focus-within:outline-2"
>
	<MagnifyingGlassIcon size={22} aria-hidden="true" class="flex-none" />
	<input
		bind:value={query}
		type="search"
		aria-label="Search brand or model"
		placeholder="Search brand or model"
		autocomplete="off"
		class="min-w-0 flex-1 bg-transparent text-foreground outline-none placeholder:text-muted-foreground"
	/>
</label>

{#if searching}
	{#if found.length === 0}
		<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
			“{query.trim()}” is not in the catalog. Clear the search and pick the kind of part, then type
			its name.
		</p>
	{:else}
		<ul class="segments" aria-label="From the catalog">
			{#each found as item (item.id)}
				{const kind = $derived(findKind(item.type, item.subtype))}
				{#if kind !== null}
					{@render line(kind, itemName(item), kind.label, makeOfItem(item))}
				{/if}
			{/each}
		</ul>
	{/if}
{:else}
	{#each kindGroups as group, i (group.label)}
		<section aria-labelledby={`kinds-${String(i)}`}>
			<h2
				id={`kinds-${String(i)}`}
				class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground"
			>
				{group.label}
			</h2>
			<ul class="segments">
				{#each group.kinds as kind (kind.label)}
					{@render line(kind, kind.label)}
				{/each}
			</ul>
		</section>
	{/each}
{/if}
