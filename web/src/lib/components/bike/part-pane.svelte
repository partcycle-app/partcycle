<!--
  Right side of the wide bike page: the selected part, or in its place the
  form for logging a service, swapping or unmounting. Only the pane loads; the
  table and the drawing stay as they are.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { ArrowSquareOutIcon, CaretLeftIcon, XIcon } from 'phosphor-svelte';
	import PartDetail from '#lib/components/bike/part-detail.svelte';
	import { delayed, LoadingBar } from '#lib/components/loading/index.js';
	import ActionForm from '#lib/components/sheet/action-form.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Kbd from '#lib/components/ui/kbd.svelte';
	import type { UnitSystem } from '#lib/format.js';
	import {
		actionHeading,
		loadPartAction,
		type PartAction,
		type PartActionData,
		type PaneForm
	} from '#lib/part-action.js';
	import { loadPartView, type PartLists, type PartView } from '#lib/part-page.js';
	import type { Done } from '#lib/service.js';

	let {
		selected,
		form,
		lists,
		units,
		onselect,
		onaction,
		oncancel,
		onclose,
		ondone
	}: {
		selected: string | null;
		/** Shown instead of the part. */
		form: PaneForm | null;
		/** The same for every part, so they load once; new after a change. */
		lists: () => Promise<PartLists>;
		units: UnitSystem;
		onselect: (id: string) => void;
		onaction: (form: PaneForm) => void;
		/** Back from the form to the part. */
		oncancel: () => void;
		onclose: () => void;
		ondone: (done: Done) => void;
	} = $props();

	let pane: HTMLElement | undefined = $state();

	let view = $state.raw<PartView | null>(null);
	let filled = $state.raw<{ form: PaneForm; data: PartActionData } | null>(null);
	let failed = $state(false);

	/** Runs `load` for what is shown now; a later choice wins over a slow answer. */
	function latest<T>(load: Promise<T>, show: (loaded: T) => void): () => void {
		let current = true;
		failed = false;
		load.then(
			(loaded) => {
				if (current) {
					show(loaded);
				}
			},
			() => {
				if (current) {
					failed = true;
				}
			}
		);
		return () => {
			current = false;
		};
	}

	$effect(() => {
		if (form !== null || selected === null) {
			return;
		}
		return latest(loadPartView(fetch, selected, units, lists(), new Date()), (loaded) => {
			view = loaded;
		});
	});

	$effect(() => {
		const wanted = form;
		if (wanted === null) {
			return;
		}
		// The keyboard goes on in the form, not in the row that opened it.
		pane?.focus();
		return latest(loadPartAction(fetch, wanted.id, wanted.action, wanted.kind, units), (data) => {
			filled = { form: wanted, data };
		});
	});

	const ready = $derived(form !== null && filled?.form === form ? filled.data : null);
	const loading = $derived(
		!failed && (form === null ? view?.part.id !== selected : ready === null)
	);
	const slow = delayed(() => loading);
	const heading = $derived(ready === null ? null : actionHeading(ready, units, new Date()));

	function submit(event: KeyboardEvent): void {
		if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
			event.preventDefault();
			pane?.querySelector<HTMLButtonElement>('form [type=submit]')?.click();
		}
	}
</script>

<svelte:window onkeydown={form === null ? undefined : submit} />

<aside
	bind:this={pane}
	data-pane
	tabindex="-1"
	aria-labelledby="detail-title"
	aria-busy={loading}
	class="fixed inset-y-0 right-0 flex w-86 flex-col overflow-y-auto bg-panel outline-none 2xl:w-98"
>
	{#if slow.current}
		<LoadingBar class="absolute inset-x-0 top-0" />
	{/if}
	<Button
		variant="ghost"
		size="icon"
		aria-label="Close"
		class="absolute top-4 right-4"
		onclick={onclose}
	>
		<XIcon class="size-5" aria-hidden="true" />
	</Button>

	<div class="flex flex-1 flex-col gap-4 p-6 pt-5">
		{#if failed}
			<p id="detail-title" class="pr-12 text-destructive">
				Couldn't load this part. Reload to try again.
			</p>
			{#if form !== null}
				<Button variant="tonal" onclick={oncancel}>Back</Button>
			{/if}
		{:else if form !== null}
			{#if ready !== null && heading !== null}
				<header class="flex items-center gap-1.5 pr-12">
					<Button
						variant="ghost"
						size="icon"
						aria-label="Back"
						class="-ml-3 flex-none"
						onclick={oncancel}
					>
						<CaretLeftIcon class="size-5" aria-hidden="true" />
					</Button>
					<div class="min-w-0">
						<h2 id="detail-title" class="text-title leading-tight font-semibold wrap-anywhere">
							{heading.title}
						</h2>
						<p class="truncate text-small text-muted-foreground">{heading.subtitle}</p>
					</div>
				</header>
				<ActionForm
					data={ready}
					{units}
					{ondone}
					onswap={() => {
						onaction({ id: ready.subject.id, action: 'swap', kind: null });
					}}
				/>
			{/if}
		{:else if view !== null}
			{const part = $derived(view.part)}
			<PartDetail
				{view}
				{units}
				now={new Date()}
				panel
				{onselect}
				onaction={(action: PartAction, kind: string | null) => {
					onaction({ id: part.id, action, kind });
				}}
			/>
			<a
				href={resolve('/(app)/parts/[id]', { id: part.id })}
				class="flex min-h-touch items-center gap-1.5 self-start text-small font-medium hover:underline desktop:min-h-dense"
			>
				<ArrowSquareOutIcon size={18} aria-hidden="true" />Open part page
			</a>
		{/if}
	</div>

	<p
		class="sticky bottom-0 hidden flex-wrap items-center gap-x-3 gap-y-1 bg-panel px-6 py-3 text-small text-muted-foreground desktop:flex"
	>
		{#if form === null}
			<span class="flex items-center gap-1"><Kbd>↑</Kbd><Kbd>↓</Kbd> Select</span>
			{#if view?.part.serviceable === true && (view.part.retired_at ?? null) === null}
				<span class="flex items-center gap-1"><Kbd>L</Kbd> Log service</span>
			{/if}
			{#if (view?.part.mount ?? null) !== null}
				<span class="flex items-center gap-1"><Kbd>S</Kbd> Swap</span>
			{/if}
		{:else}
			<span class="flex items-center gap-1"><Kbd>Esc</Kbd> Back</span>
			<span class="flex items-center gap-1"><Kbd>Ctrl ↵</Kbd> Save</span>
		{/if}
	</p>
</aside>
