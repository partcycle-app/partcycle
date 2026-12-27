<!--
	Brand and model of a part, a row of a segmented list. Any text counts; what
	the catalog knows is suggested in a list below while typing.
-->
<script lang="ts">
	import { CaretDownIcon } from 'phosphor-svelte';
	import OptionList from '#lib/components/ui/option-list.svelte';
	import { optionId } from '#lib/components/ui/option-list.js';
	import type { components } from '#lib/api/schema.js';
	import { findItem, itemName, suggestItems } from '#lib/parts/mounting.js';

	let {
		value = $bindable(),
		catalog,
		type,
		stacked = false
	}: {
		value: string;
		catalog: components['schemas']['CatalogItem'][];
		/** Only models of this type are suggested. */
		type: components['schemas']['ComponentType'];
		/** The label above the text instead of beside it. */
		stacked?: boolean;
	} = $props();

	const id = $props.id();
	const listId = `${id}-models`;
	let wanted = $state(false);
	/** Whether something was typed since the list opened; until then it shows all. */
	let typed = $state(false);
	/** Index of the suggestion that Enter picks, -1 to keep what was typed. */
	let active = $state(-1);
	let field: HTMLInputElement | undefined = $state();

	const known = $derived(catalog.some((item) => item.type === type));
	const options = $derived(
		suggestItems(catalog, type, typed ? value : '').map((item) => ({
			id: item.id,
			label: itemName(item)
		}))
	);
	const selected = $derived(findItem(catalog, type, value)?.id);
	const open = $derived(wanted && options.length > 0);

	function show(): void {
		if (!wanted) {
			wanted = true;
			typed = false;
			active = -1;
		}
	}

	function close(): void {
		wanted = false;
	}

	function pick(option: string): void {
		value = options.find((entry) => entry.id === option)?.label ?? value;
		close();
	}

	function keydown(event: KeyboardEvent): void {
		if (event.ctrlKey || event.metaKey || event.isComposing) {
			return;
		}
		if (event.key === 'Escape' && open) {
			// Closes the list, not the sheet around it.
			event.preventDefault();
			event.stopPropagation();
			close();
		} else if (event.key === 'Enter' && open) {
			const option = options[active];
			if (option !== undefined) {
				// Does not send the form.
				event.preventDefault();
				pick(option.id);
			}
		} else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && known) {
			event.preventDefault();
			if (open) {
				const step = event.key === 'ArrowDown' ? 1 : -1;
				active = Math.min(Math.max(active + step, -1), options.length - 1);
			} else {
				close();
				show();
			}
		}
	}
</script>

{#snippet input(look: string)}
	<input
		bind:this={field}
		bind:value
		type="text"
		role={known ? 'combobox' : undefined}
		aria-expanded={known ? open : undefined}
		aria-controls={known ? listId : undefined}
		aria-autocomplete={known ? 'list' : undefined}
		aria-activedescendant={open && active !== -1 ? optionId(listId, active) : undefined}
		autocomplete="off"
		autocorrect="off"
		spellcheck="false"
		maxlength={200}
		placeholder="Optional"
		onclick={show}
		oninput={() => {
			wanted = true;
			typed = true;
			active = -1;
		}}
		onblur={close}
		onkeydown={keydown}
		class={[
			'bg-transparent outline-none placeholder:font-normal placeholder:text-muted-foreground',
			look
		]}
	/>
{/snippet}

<div class="relative grid grid-cols-1">
	<label
		class={[
			'flex min-w-0 cursor-text items-center rounded-[inherit] px-4 -outline-offset-2 outline-ring focus-within:outline-2',
			stacked ? 'gap-3 py-2' : 'gap-4'
		]}
	>
		{#if stacked}
			<span class="min-w-0 flex-1">
				<span class="block text-small text-muted-foreground">Brand and model</span>
				{@render input('block w-full font-medium')}
			</span>
		{:else}
			<span class="font-medium">Brand and model</span>
			{@render input('min-w-0 flex-1 self-stretch text-right font-semibold')}
		{/if}
		{#if known}
			<CaretDownIcon
				size={16}
				weight="bold"
				aria-hidden="true"
				class={['flex-none', !stacked && '-ml-2']}
			/>
		{/if}
	</label>
	{#if known}
		<OptionList
			id={listId}
			label="Models"
			{options}
			{selected}
			{active}
			{open}
			onpick={(option: string) => {
				pick(option);
				// Puts the keyboard of a phone away.
				field?.blur();
			}}
		/>
	{/if}
</div>
