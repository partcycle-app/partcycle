<!--
  Brand and model of a part in its line of the table: a button with what it is,
  and while editing two fields side by side. Tab goes on with the next part.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { CaretDownIcon } from 'phosphor-svelte';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import type { SetupPart } from '#lib/bikes/setup.js';
	import MakeFields from '#lib/components/parts/make-fields.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { Make } from '#lib/parts/make.js';
	import { cn } from '#lib/utils.js';

	let {
		setup,
		part,
		editing,
		onedit,
		onstep
	}: {
		setup: BikeSetup;
		part: SetupPart;
		/** The field to start in, `null` while it is only shown. */
		editing: keyof Make | null;
		onedit: (field: keyof Make | null) => void;
		/** Edits the part after this one, or before it. Whether there is one. */
		onstep: (by: 1 | -1) => boolean;
	} = $props();

	const made = $derived(setup.makeOf(part));
	const other = $derived(setup.sameAs(part));

	let button = $state<HTMLElement | null>(null);
	let group: HTMLDivElement | undefined = $state();

	function focus(field: keyof Make): void {
		const input = group?.querySelectorAll('input')[field === 'brand' ? 0 : 1];
		input?.focus();
		input?.select();
	}

	$effect(() => {
		if (editing !== null) {
			focus(editing);
		}
	});

	async function leave(): Promise<void> {
		onedit(null);
		await tick();
		// The keyboard goes on where it was.
		button?.focus();
	}

	function keydown(event: KeyboardEvent): void {
		if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.isComposing) {
			return;
		}
		if (event.key === 'Enter' || event.key === 'Escape') {
			event.preventDefault();
			void leave();
		} else if (event.key === 'Tab') {
			const inputs = [...(group?.querySelectorAll('input') ?? [])];
			const edge = event.shiftKey ? inputs.at(0) : inputs.at(-1);
			if (event.target === edge && onstep(event.shiftKey ? -1 : 1)) {
				event.preventDefault();
			}
		}
	}
</script>

{#if editing === null}
	<Button
		bind:ref={button}
		variant="ghost"
		aria-label={`Brand and model, ${part.name}: ${made === '' ? 'none' : made}. Change`}
		onclick={() => {
			onedit('brand');
		}}
		class={cn(
			'w-full min-w-0 justify-start gap-2 pr-2.5 pl-3 font-normal desktop:h-8 desktop:min-h-0 desktop:pr-2.5 desktop:pl-3',
			made === '' && 'text-muted-foreground'
		)}
	>
		<span class="truncate">{made === '' ? 'Add' : made}</span>
		<CaretDownIcon aria-hidden="true" class="ml-auto size-4 flex-none" />
	</Button>
{:else}
	<!-- The keys are those of its fields. -->
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		bind:this={group}
		role="group"
		aria-label={`Brand and model, ${part.name}`}
		onkeydown={keydown}
		onfocusout={(event) => {
			if (!(event.relatedTarget instanceof Node && group?.contains(event.relatedTarget) === true)) {
				onedit(null);
			}
		}}
		class="grid w-full min-w-0 grid-cols-2 gap-0.5 *:rounded-xs *:first:rounded-l-full *:last:rounded-r-full"
	>
		<MakeFields
			bind:make={
				() => part.make,
				(make) => {
					setup.setMake(part, make);
				}
			}
			catalog={setup.catalog}
			type={part.type}
			bikeType={setup.build?.bike_type ?? null}
			look="inline"
			onbrand={() => {
				focus('model');
			}}
			offer={other === null
				? null
				: {
						make: other.make,
						label: setup.makeOf(other),
						note: `Same as ${other.name.toLowerCase()}`
					}}
		/>
	</div>
{/if}
