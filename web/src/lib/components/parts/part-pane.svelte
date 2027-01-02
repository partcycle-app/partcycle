<!--
  Right side of the wide bike page and part page: the selected part, or in its place the
  form for logging a service, swapping, mounting or adding. Only the pane loads; the
  table and the drawing stay as they are.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { ArrowSquareOutIcon, PencilSimpleIcon, TrashIcon, XIcon } from 'phosphor-svelte';
	import BackHeader from '#lib/components/ui/back-header.svelte';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import AddPartForm from './add-part-form.svelte';
	import { delayed, LoadingBar } from '#lib/components/loading/index.js';
	import ActionForm from './action-form.svelte';
	import ChainQuestion from '#lib/components/service/chain-question.svelte';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Kbd from '#lib/components/ui/kbd.svelte';
	import Select from '#lib/components/ui/select.svelte';
	import { askText, askTitle, type Logged } from '#lib/service/chain-condition.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { isCovered } from '#lib/shared/keys.js';
	import type { AddForm, PaneForm, PartAction } from '#lib/parts/part-action.js';
	import { actionHeading, loadPartForm, type PartFormData } from '#lib/parts/part-forms.js';
	import {
		findKind,
		firstPlace,
		kindGroups,
		kindGroupsFor,
		loadAddPart,
		mountPlaces,
		type AddPartData,
		type MountPlace,
		type PartKind
	} from '#lib/parts/mounting.js';
	import {
		loadPartView,
		type PartLists,
		type PartPage,
		type PartView
	} from '#lib/parts/part-page.js';
	import type { LogLine } from '#lib/parts/log.js';
	import { partFacts } from '#lib/parts/part-life.js';
	import type { ReminderHeader } from '#lib/service/reminder.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import type { Done } from '#lib/shared/undo.js';
	import LogEntryDetail from './log-entry-detail.svelte';
	import PartFacts from './part-facts.svelte';
	import PartPanel from './part-panel.svelte';
	import PartUpkeep from './part-upkeep.svelte';

	let {
		selected,
		entry = null,
		own,
		form,
		lists,
		units,
		onback,
		onselect,
		onaction,
		onadd,
		oncancel,
		onclose,
		ondone,
		ondelete
	}: {
		selected: string | null;
		/** An entry of the log to show above its part; the bike's own have no part. */
		entry?: LogLine | null;
		/** The part of the page itself, already loaded; the pane leaves out what the page shows. */
		own?: PartPage;
		/** Shown instead of the part. */
		form: PaneForm | AddForm | null;
		/** The same for every part, so they load once; new after a change. */
		lists: () => Promise<PartLists>;
		units: UnitSystem;
		/** To the part that the selected one was opened from; unset if it was not. */
		onback?: () => void;
		/** A part mounted on this one; without it, its page opens. */
		onselect?: (id: string) => void;
		onaction: (form: PaneForm) => void;
		onadd: (form: AddForm) => void;
		/** Back from the form to the part. */
		oncancel: () => void;
		onclose: () => void;
		ondone: (done: Done) => void;
		ondelete?: (entry: LogLine) => void;
	} = $props();

	/** The service being corrected, of the entry or of the part's history. */
	let correcting = $state.raw<{ service: LoggedService; partName: string } | null>(null);

	let pane: HTMLElement | undefined = $state();

	let other = $state.raw<PartView | null>(null);
	/** The way back of the part shown, which stays while the next one loads. */
	let wayBack = $state.raw<(() => void) | undefined>();
	const view = $derived(own ?? other);
	/** Logged, but there is a question left. */
	let asking = $state.raw<{ form: PaneForm; done: Logged } | null>(null);
	let filled = $state.raw<{ form: PaneForm; data: PartFormData } | null>(null);
	let adding = $state.raw<{ form: AddForm; data: AddPartData } | null>(null);
	/** Label of the kind to add, where the form does not come with one; `null` until chosen. */
	let kindLabel = $state<string | null>(null);
	/** "Add part" shows the page for a reminder, with a title of its own. */
	let reminding = $state(false);
	let failed = $state(false);
	/** Counts "Try again". */
	let tries = $state(0);

	/** Runs `load` for what is shown now; a later choice wins over a slow answer. */
	function latest<T>(load: Promise<T>, show: (loaded: T) => void): () => void {
		let current = true;
		const mine = tries;
		failed = false;
		load.then(
			(loaded) => {
				if (current && mine === tries) {
					show(loaded);
				}
			},
			() => {
				if (current && mine === tries) {
					failed = true;
				}
			}
		);
		return () => {
			current = false;
		};
	}

	$effect(() => {
		if (form !== null || selected === null || own !== undefined) {
			return;
		}
		return latest(loadPartView(fetch, selected, units, lists(), new Date()), (part) => {
			other = part;
			wayBack = onback;
		});
	});

	$effect(() => {
		const wanted = form;
		if (wanted === null) {
			return;
		}
		// The keyboard goes on in the form, not in the row that opened it.
		pane?.focus();
		if (wanted.action === 'add') {
			reminding = false;
			return latest(loadAddPart(fetch), (data) => {
				adding = { form: wanted, data };
			});
		}
		const load = loadPartForm(fetch, wanted, () => units);
		return latest(load, (data) => {
			filled = { form: wanted, data };
		});
	});

	const ready = $derived(form !== null && filled?.form === form ? filled.data : null);
	const asked = $derived(asking?.form === form ? asking.done : null);
	const add = $derived.by(() => {
		if (form?.action !== 'add' || adding?.form !== form) {
			return null;
		}
		const { data } = adding;
		const { type, subtype = null, make, place, fresh = false } = form;
		const fitting = form.bike === undefined ? [] : kindGroupsFor(form.bike, data);
		// A bike that is gone by now leaves the free choice.
		const bike = data.bikes.find((b) => b.id === form.bike && fitting.length > 0) ?? null;
		const groups = bike === null ? kindGroups : fitting;
		const placesFor = (k: PartKind): MountPlace[] =>
			mountPlaces(k.type, bike === null ? data.bikes : [bike], data.parts, data.types);
		const kinds = groups.flatMap((group) => group.kinds);
		const kind =
			type === null
				? (kinds.find((k) => k.label === kindLabel) ??
					// On a bike, first what it is missing.
					(bike === null ? null : kinds.find((k) => firstPlace(placesFor(k))?.current === null)) ??
					kinds[0])
				: findKind(type, subtype);
		if (kind === undefined || kind === null) {
			return null;
		}
		const places = placesFor(kind);
		const spot =
			places.find((p) => p.key === place) ??
			(bike !== null && places.length === 1 ? places[0] : undefined);
		return { data, kind, make, fresh, groups, bike, choose: type === null, place: spot ?? null };
	});
	const loading = $derived(
		!failed &&
			(form === null
				? selected !== null && view?.part.id !== selected
				: ready === null && add === null)
	);
	// An entry and its part change together, not one after the other.
	let last: LogLine | null = null;
	const line = $derived.by(() => {
		if (!loading || last === null) {
			last = entry;
		}
		return last;
	});
	/** Whether the pane ends with "Edit entry" and "Delete entry"; those of the part would look the same. */
	const entryActions = $derived(line !== null && line.kind !== 'parts' && ondelete !== undefined);
	const slow = delayed(() => loading);
	const heading = $derived(ready === null ? null : actionHeading(ready, units, new Date()));

	function formDone(done: Logged): void {
		if (done.question !== undefined && form !== null && form.action !== 'add') {
			asking = { form, done };
			pane?.focus();
		} else {
			ondone(done);
		}
	}

	/** A form for the part that is shown. */
	function openForm(action: PartAction, kind: string | null, pushBack = false): void {
		if (view !== null) {
			onaction({ id: view.part.id, action, kind, pushBack });
		}
	}

	function submit(event: KeyboardEvent): void {
		if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !isCovered()) {
			event.preventDefault();
			pane?.querySelector<HTMLButtonElement>('form [type=submit]')?.click();
		}
	}
</script>

<svelte:window onkeydown={form === null ? undefined : submit} />

{#snippet backHeader(title: string, note: string, back: () => void)}
	<BackHeader id="detail-title" {title} {note} {back} class="pr-12" />
{/snippet}

<SidePane
	bind:element={pane}
	tabindex={-1}
	aria-labelledby="detail-title"
	aria-busy={loading}
	class="outline-none"
>
	{#if slow.current}
		<LoadingBar class="absolute inset-x-0 top-0" />
	{/if}
	{#if own === undefined}
		<Button
			variant="ghost"
			size="icon"
			aria-label="Close"
			class="absolute top-4 right-4"
			onclick={form?.action === 'add' ? oncancel : onclose}
		>
			<XIcon class="size-5" aria-hidden="true" />
		</Button>
	{/if}

	<div class="flex flex-1 flex-col gap-4 p-6 pt-5">
		{#if failed}
			<p id="detail-title" class="pr-12 text-destructive">
				Couldn't load this part. Check your connection and try again.
			</p>
			<div class="flex gap-2">
				<Button onclick={() => (tries += 1)}>Try again</Button>
				{#if form !== null}
					<Button variant="tonal" onclick={oncancel}>Back</Button>
				{/if}
			</div>
		{:else if form !== null}
			{#if add !== null}
				{#if !reminding}
					<header class="pr-12">
						<h2 id="detail-title" class="text-title leading-tight font-semibold">
							{add.choose ? 'Add part' : `Add ${add.kind.label.toLowerCase()}`}
						</h2>
						<p class="truncate text-small text-muted-foreground">
							{add.place?.label ?? add.bike?.name ?? 'Into stock or straight onto a bike'}
						</p>
					</header>
					{#if add.choose}
						<Select
							bind:value={() => add.kind.label, (label) => (kindLabel = label)}
							aria-label="Kind of part"
						>
							{#each add.groups as group (group.label)}
								<optgroup label={group.label}>
									{#each group.kinds as kind (kind.label)}
										<option value={kind.label}>{kind.label}</option>
									{/each}
								</optgroup>
							{/each}
						</Select>
					{/if}
				{/if}
				{#key add.kind}
					<AddPartForm
						data={add.data}
						kind={add.kind}
						place={add.place}
						bike={add.bike?.id}
						fresh={add.fresh}
						make={add.make}
						{units}
						bind:reminding
						{ondone}
					>
						{#snippet subheader({ title, note, back }: ReminderHeader)}
							{@render backHeader(title, note, back)}
						{/snippet}
					</AddPartForm>
				{/key}
			{:else if asked?.question !== undefined}
				<header class="pr-12">
					<h2 id="detail-title" class="text-title leading-tight font-semibold">{askTitle}</h2>
					<p class="text-small text-muted-foreground">{askText}</p>
				</header>
				<ChainQuestion question={asked.question} done={asked} {units} {ondone} />
			{:else if ready !== null && heading !== null}
				{@render backHeader(heading.title, heading.subtitle, oncancel)}
				<ActionForm
					data={ready}
					{units}
					ondone={formDone}
					onswap={() => {
						onaction({ id: ready.subject.id, action: 'swap', kind: null });
					}}
					{onadd}
					onretire={() => {
						onaction({ id: ready.subject.id, action: 'retire', kind: null });
					}}
				/>
			{/if}
		{:else if line !== null && (selected === null || view === null)}
			<LogEntryDetail {line} />
		{:else if view !== null}
			{const part = $derived(view.part)}
			{#if line !== null}
				<LogEntryDetail {line} />
			{/if}
			{#if own !== undefined}
				<PartUpkeep view={own} {units} now={new Date()} onaction={openForm} />
				<PartFacts facts={partFacts(own, units)} />
			{:else}
				<PartPanel
					{view}
					{units}
					now={new Date()}
					titled={line === null}
					marked={line?.historyId ?? null}
					editable={!entryActions}
					back={wayBack}
					{onselect}
					onremind={(id: string) => {
						onaction({ id, action: 'remind', kind: null });
					}}
					oncorrect={(service: LoggedService) => {
						correcting = { service, partName: part.name };
					}}
					onaction={openForm}
				/>
			{/if}
			{#if own === undefined && line === null}
				<a
					href={resolve('/(app)/parts/[id]', { id: part.id })}
					class="flex min-h-touch items-center gap-1.5 self-start text-small font-medium hover:underline desktop:min-h-dense"
				>
					<ArrowSquareOutIcon size={18} aria-hidden="true" />Open part page
				</a>
			{/if}
		{/if}
		{#if !failed && form === null && line !== null && entryActions && ondelete}
			<div class="mt-auto grid auto-cols-fr grid-flow-col gap-2">
				{const service = $derived(line.service)}
				{#if service !== null}
					<Button
						variant="tonal"
						onclick={() => (correcting = { service, partName: line.part.name })}
					>
						<PencilSimpleIcon aria-hidden="true" />Edit entry
					</Button>
				{/if}
				<Button
					variant="tonal"
					onclick={() => {
						ondelete(line);
					}}
				>
					<TrashIcon aria-hidden="true" />Delete entry
				</Button>
			</div>
		{/if}
	</div>

	<p
		class="sticky bottom-0 hidden flex-wrap items-center gap-x-3 gap-y-1 bg-panel px-6 py-3 text-small text-muted-foreground desktop:flex"
	>
		{#if form === null}
			{#if own === undefined}
				<span class="flex items-center gap-1"><Kbd>↑</Kbd><Kbd>↓</Kbd> Select</span>
			{/if}
			{#if view?.part.serviceable === true && view.part.retired_at === null}
				<span class="flex items-center gap-1"><Kbd>L</Kbd> Log service</span>
			{/if}
			{#if (view?.part.mount ?? null) !== null}
				<span class="flex items-center gap-1"><Kbd>S</Kbd> Swap</span>
			{:else if view?.part.retired_at === null}
				<span class="flex items-center gap-1"><Kbd>M</Kbd> Mount</span>
			{/if}
		{:else if asked !== null}
			<span class="flex items-center gap-1"><Kbd>Esc</Kbd> Close</span>
		{:else}
			<span class="flex items-center gap-1"><Kbd>Esc</Kbd> Back</span>
			<span class="flex items-center gap-1"><Kbd>Ctrl ↵</Kbd> Save</span>
		{/if}
	</p>
</SidePane>

{#if correcting !== null}
	<EditServiceSheet {...correcting} onclose={() => (correcting = null)} />
{/if}
