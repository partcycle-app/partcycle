<!--
	A field for any text, with what fits it suggested in a list below while
	typing: a row of a segmented list, or a small one in a line of a table.
-->
<script lang="ts">
	import { CaretDownIcon } from 'phosphor-svelte';
	import OptionList from '#lib/components/ui/option-list.svelte';
	import { optionId } from '#lib/components/ui/option-list.js';

	let {
		label,
		value = $bindable(),
		suggest,
		selected,
		maxlength,
		look = 'row',
		onpick
	}: {
		label: string;
		value: string;
		/** What fits the typed text; all there is for an empty one. */
		suggest: (query: string) => { id: string; label: string; note?: string | undefined }[];
		/** Id of the suggestion that the text stands for. */
		selected: string | undefined;
		maxlength: number;
		/**
		 * `row` has the label beside the text, `stacked` above it. `inline` is for
		 * a line of a table: the label is the placeholder, the list opens with the
		 * focus.
		 */
		look?: 'row' | 'stacked' | 'inline';
		/** Gets the id of the suggestion and sets the text. */
		onpick: (option: string) => void;
	} = $props();

	const id = $props.id();
	const listId = `${id}-options`;
	let wanted = $state(false);
	/** Whether something was typed since the list opened; until then it shows all. */
	let typed = $state(false);
	/** Index of the suggestion that Enter picks, -1 to keep what was typed. */
	let active = $state(-1);
	let field: HTMLInputElement | undefined = $state();

	const inline = $derived(look === 'inline');

	const known = $derived(suggest('').length > 0);
	const options = $derived(suggest(typed ? value : ''));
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
		onpick(option);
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

{#snippet input(style: string)}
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
		{maxlength}
		aria-label={inline ? label : undefined}
		placeholder={inline ? label : 'Optional'}
		onfocus={() => {
			if (inline) {
				show();
			}
		}}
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
			style
		]}
	/>
{/snippet}

<div class="relative grid grid-cols-1">
	<label
		class={[
			'flex min-w-0 cursor-text items-center rounded-[inherit] -outline-offset-2 outline-ring focus-within:outline-2',
			look === 'row' && 'gap-4 px-4',
			look === 'stacked' && 'gap-3 px-4 py-2',
			inline && 'h-touch gap-1 bg-raised pr-2.5 pl-3 desktop:h-8'
		]}
	>
		{#if inline}
			{@render input('w-full min-w-0 flex-1 self-stretch')}
		{:else if look === 'stacked'}
			<span class="min-w-0 flex-1">
				<span class="block text-small text-muted-foreground">{label}</span>
				{@render input('block w-full font-medium')}
			</span>
		{:else}
			<span class="font-medium">{label}</span>
			{@render input('min-w-0 flex-1 self-stretch text-right font-semibold')}
		{/if}
		{#if known}
			<CaretDownIcon
				size={16}
				weight="bold"
				aria-hidden="true"
				class={['flex-none', look === 'row' && '-ml-2', inline && open && 'rotate-180']}
			/>
		{/if}
	</label>
	{#if known}
		<OptionList
			id={listId}
			label={`${label} suggestions`}
			{options}
			{selected}
			{active}
			{open}
			wide={inline}
			onpick={(option: string) => {
				pick(option);
				if (!inline) {
					// Puts the keyboard of a phone away.
					field?.blur();
				}
			}}
		/>
	{/if}
</div>
