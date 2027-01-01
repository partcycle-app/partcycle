<!--
	What fits below a search field, for a field with role `combobox`. The focus
	stays in the field: `active` is the option its keys are on. Needs a parent
	with a position.
-->
<script lang="ts">
	import { CheckIcon } from 'phosphor-svelte';
	import { optionId } from './option-list.js';

	let {
		id,
		label,
		options,
		selected,
		active,
		open,
		wide = false,
		onpick
	}: {
		/** For `aria-controls` of the field. */
		id: string;
		/** Accessible name, e.g. "Products". */
		label: string;
		/** `note`, e.g. a category, stands behind the label, below it in a `wide` list. */
		options: { id: string; label: string; note?: string | undefined }[];
		/** Id of the chosen option. */
		selected: string | undefined;
		/** Index of the option Enter picks, -1 for none. */
		active: number;
		open: boolean;
		/** Wider than its field where that is narrow, and brought into view. */
		wide?: boolean;
		/** Gets the id of the option. */
		onpick: (option: string) => void;
	} = $props();

	let list: HTMLDivElement | undefined = $state();

	$effect(() => {
		if (open) {
			if (wide) {
				list?.scrollIntoView({ block: 'nearest' });
			}
			const at = active === -1 ? options.findIndex((option) => option.id === selected) : active;
			list?.children[at]?.scrollIntoView({ block: 'nearest' });
		}
	});
</script>

<div
	bind:this={list}
	{id}
	role="listbox"
	aria-label={label}
	tabindex="-1"
	hidden={!open}
	onmousedown={(event) => {
		// The field keeps the focus, or the list would close before the tap counts.
		event.preventDefault();
	}}
	class={[
		'absolute inset-x-0 top-full z-10 mt-1 max-h-72 scroll-area overflow-y-auto rounded-lg bg-popover p-1.5 text-popover-foreground shadow-lg',
		wide && 'min-w-60 scroll-mb-4'
	]}
>
	{#each options as option, i (option.id)}
		<button
			type="button"
			role="option"
			id={optionId(id, i)}
			tabindex="-1"
			aria-selected={option.id === selected}
			data-active={i === active || undefined}
			onclick={() => {
				onpick(option.id);
			}}
			class="flex min-h-touch w-full items-center gap-3 rounded-md px-3 py-2 text-left font-medium hover:bg-selected data-active:bg-selected desktop:min-h-dense desktop:text-small"
		>
			<span class={['flex min-w-0 flex-1', wide ? 'flex-col' : 'items-center gap-3']}>
				<span class="min-w-0 flex-1 wrap-anywhere">{option.label}</span>
				{#if option.note !== undefined}
					<span class="flex-none text-small font-normal text-muted-foreground">{option.note}</span>
				{/if}
			</span>
			{#if option.id === selected}
				<CheckIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			{/if}
		</button>
	{/each}
</div>
