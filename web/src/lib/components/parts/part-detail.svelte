<!--
  A part: what is left on its rules and wear, actions, distance, mounted parts
  and history. The part page shows it below its title; the wide bike page
  shows it with a title of its own as the detail panel (`panel`). Next to the wide
  part page it is `brief`.
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		ArchiveIcon,
		ArrowCounterClockwiseIcon,
		ArrowsLeftRightIcon,
		CaretLeftIcon,
		MinusCircleIcon,
		PencilSimpleIcon,
		PlusCircleIcon,
		PlusIcon,
		TrashIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PartRow from './part-row.svelte';
	import RuleCard from '#lib/components/service/rule-card.svelte';
	import SetUpButton from '#lib/components/service/set-up-button.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { showDone } from '#lib/components/service/done.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import OwnIntervalForm from '#lib/components/service/own-interval-form.svelte';
	import ReminderForm from '#lib/components/service/reminder-form.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import { RemainingValue } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import {
		type UnitSystem,
		formatDistance,
		formatHours,
		formatShortDate
	} from '#lib/shared/format.js';
	import { ruleAction, statusOf, taskAction } from '#lib/service/status.js';
	import type { PartAction } from '#lib/parts/part-action.js';
	import type { PartView } from '#lib/parts/part-page.js';
	import { mountedSince, partNote, wearRow } from '#lib/parts/part.js';
	import type { HistoryEntry } from '#lib/parts/history.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import { reminderRule, type Reminder } from '#lib/service/reminder.js';
	import { intervalProblem } from '#lib/service/rule-card.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import { setUpRules } from '#lib/service/suggested-rules.js';
	import { cn, onPlainClick } from '#lib/utils.js';

	let {
		view,
		units,
		now,
		panel = false,
		brief = false,
		titled = panel && !brief,
		marked = null,
		editable = true,
		onselect,
		onaction
	}: {
		view: PartView;
		units: UnitSystem;
		now: Date;
		/** Shown beside the bike drawing: denser, with its own title. */
		panel?: boolean;
		/** Only what comes up and what can be done, next to a page that shows the rest. */
		brief?: boolean;
		/** With a title of its own; without, it says that it is about the part as it is now. */
		titled?: boolean;
		/** Entry of the history to mark, by its id. */
		marked?: string | null;
		/** Whether the part itself can be edited and deleted from here. */
		editable?: boolean;
		/** Clicking a mounted part selects it instead of opening its page. */
		onselect?: (id: string) => void;
		/** Opens the form in place instead of its sheet. */
		onaction?: (action: PartAction, kind: string | null, pushBack?: boolean) => void;
	} = $props();

	const part = $derived(view.part);
	const mount = $derived(part.mount ?? null);
	const serviceable = $derived(part.serviceable && (part.retired_at ?? null) === null);
	const idPrefix = $derived(panel ? 'detail-' : '');

	const rank = { due: 0, soon: 1, ok: 2 } as const;
	const rules = $derived(
		view.rules
			.map((rule) => ({ rule, status: statusOf(rule), action: taskAction(rule) }))
			.sort(
				(a, b) => rank[a.status] - rank[b.status] || b.rule.status.progress - a.rule.status.progress
			)
	);
	const due = $derived(rules[0]?.status === 'due' ? rules[0] : undefined);
	const wear = $derived(
		part.wear.flatMap((entry) => {
			const row = wearRow(entry, now);
			return row === null ? [] : [{ ...row, kind: entry.kind }];
		})
	);

	function sheet(name: PartAction, kind: string | null = null): string {
		const path = resolve('/(app)/parts/[id]/[action=action]', { id: part.id, action: name });
		return kind === null ? path : `${path}?kind=${encodeURIComponent(kind)}`;
	}

	function open(action: PartAction, kind: string | null = null, pushBack = false) {
		return (
			onaction &&
			onPlainClick(() => {
				onaction(action, kind, pushBack);
			})
		);
	}

	/** The rule whose own interval is being set. */
	let editingId = $state<string | null>(null);
	const editing = $derived(view.rules.find((rule) => rule.id === editingId) ?? null);
	/** The part that gets another reminder. */
	let addingTo = $state<string | null>(null);
	/** The form in place of the details. */
	const form = $derived(
		editing !== null
			? {
					title: 'Your own interval',
					subtitle: `${ruleAction(editing.kind)}, ${part.name}`
				}
			: addingTo === part.id && view.reminderKinds.length > 0
				? { title: 'Add reminder', subtitle: part.name }
				: null
	);

	function closeForm(): void {
		editingId = null;
		addingTo = null;
	}

	async function saved(done: Done): Promise<void> {
		showDone(done);
		await refreshAll();
		closeForm();
	}

	/** Sets up another reminder; says what went wrong. */
	async function remind(reminder: Reminder): Promise<string | null> {
		const rule = reminderRule(reminder, view.templates, units);
		if (rule === null) {
			return intervalProblem;
		}
		const done = await setUpRules([{ component_id: part.id, ...rule }], units);
		if (typeof done === 'string') {
			return done;
		}
		await saved(done);
		return null;
	}

	/** The service of the history being corrected. */
	let correcting = $state.raw<LoggedService | null>(null);

	const restoring = new Saving();

	/** Takes a retired part back into stock. */
	async function restore(): Promise<void> {
		const { id, name, retired_at: before } = part;
		const retireAt = (at: string | null) =>
			api.PATCH('/v1/components/{id}', { params: { path: { id } }, body: { retired_at: at } });
		await restoring.run(async () => {
			const answer = await ask(retireAt(null));
			if (!answer.ok) {
				return answer.message;
			}
			showDone({ message: `${name} is in stock`, undo: () => retireAt(before ?? null) });
			await refreshAll();
			return null;
		});
	}

	const label = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const row = $derived(
		cn('flex items-center gap-3.5 px-4 py-2.5 hover:bg-raised', panel && 'desktop:min-h-row-dense')
	);
	// Equal widths, unless a label needs more on a small phone.
	const actionButton = 'min-w-fit flex-1 gap-1.5 px-1 min-[22.5rem]:px-2 desktop:px-2';

	const historyRow = 'flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2';
</script>

{#snippet event(entry: HistoryEntry)}
	<time
		datetime={entry.at.toISOString()}
		class="min-w-14 flex-none text-small text-muted-foreground"
	>
		{entry.date}
	</time>
	<span class="min-w-0 flex-1">
		{entry.text}
		{#if entry.service !== null && entry.service.product !== null}
			<span class="block text-small font-normal text-muted-foreground">
				{entry.service.product}
			</span>
		{/if}
	</span>
{/snippet}

{#snippet ownForm()}
	{#if editing !== null}
		<OwnIntervalForm
			rule={editing}
			types={view.types}
			{units}
			{now}
			ondone={(done: Done) => void saved(done)}
		/>
	{:else}
		<ReminderForm
			kinds={view.reminderKinds}
			templates={view.templates}
			types={view.types}
			{units}
			label="Set up reminder"
			save={remind}
		/>
	{/if}
{/snippet}

{#if form !== null && panel}
	<header class="flex items-center gap-1.5 pr-12">
		<Button
			variant="ghost"
			size="icon"
			aria-label="Back"
			class="-ml-3 flex-none"
			onclick={closeForm}
		>
			<CaretLeftIcon class="size-5" aria-hidden="true" />
		</Button>
		<div class="min-w-0">
			<h2 class="text-title leading-tight font-semibold">{form.title}</h2>
			<p class="truncate text-small text-muted-foreground">{form.subtitle}</p>
		</div>
	</header>
	{@render ownForm()}
{:else}
	{@render detail()}
{/if}

{#if form !== null && !panel}
	<Sheet
		title={form.title}
		subtitle={form.subtitle}
		label={`${form.title}: ${form.subtitle}`}
		onclose={closeForm}
	>
		{#snippet icon()}<PartIcon type={part.type} class="size-7" />{/snippet}
		{@render ownForm()}
	</Sheet>
{/if}

{#snippet detail()}
	{#if titled}
		<header class="pr-12">
			<h2 id="detail-title" class="text-title font-semibold wrap-anywhere">{part.name}</h2>
			<p class="text-small text-muted-foreground">{partNote(part, view.bike, now)}</p>
		</header>
	{/if}

	{#if brief}
		<h2 id="detail-title" class="text-lead font-semibold">
			{serviceable ? 'Service' : 'Actions'}
		</h2>
	{:else if panel && !titled}
		<h3 class="-mb-2 px-4 text-small font-medium text-muted-foreground">{part.name} now</h3>
	{/if}

	{#if rules.length + wear.length + view.suggested.length + view.reminderKinds.length > 0}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- sheet() resolve()s the path -->
		<div class="segments">
			{#each rules as { rule, action }, index (rule.id)}
				<RuleCard
					{rule}
					{action}
					{units}
					{now}
					partName={part.name}
					wax={rule.kind === 'wax' ? view.wax : null}
					filled={index === 0 && due !== undefined}
					logHref={sheet(action.sheet, action.kind)}
					pushBackHref={`${sheet('service', rule.kind)}&push`}
					onlog={open(action.sheet, action.kind)}
					onpushback={open('service', rule.kind, true)}
					onown={() => {
						editingId = rule.id;
					}}
				/>
			{/each}
			{#each wear as entry (entry.kind)}
				<a href={sheet('service', 'measure')} onclick={open('service', 'measure')} class={row}>
					<span class="min-w-0 flex-1">
						<span class="block font-medium">{entry.label}</span>
						<span class="block text-small text-muted-foreground">{entry.note}</span>
					</span>
					<RemainingValue status={entry.status} value={entry.value} left={entry.left} />
				</a>
			{/each}
			{#each view.suggested as { template, action, note } (template)}
				<div class="flex min-h-row-dense items-center gap-3 py-1.5 pr-1 pl-4">
					<span class="min-w-0 flex-1">
						<span class="block font-medium">{action}</span>
						<span class="block text-small text-muted-foreground">{note}</span>
					</span>
					<SetUpButton
						id={part.id}
						templates={[template]}
						label={`Set up reminder: ${action}, ${part.name}`}
						{units}
						class="flex-none"
					/>
				</div>
			{/each}
			{#if view.reminderKinds.length > 0}
				<div class="flex min-h-row-dense items-center gap-3 py-1.5 pr-1 pl-4">
					<span class="min-w-0 flex-1">
						<span class="block font-medium">Another reminder</span>
						<span class="block text-small text-muted-foreground">
							Pick the service and interval
						</span>
					</span>
					<Button
						variant="ghost"
						aria-label={`Add reminder, ${part.name}`}
						class="flex-none"
						onclick={() => {
							addingTo = part.id;
						}}
					>
						<PlusIcon weight="bold" aria-hidden="true" />Add
					</Button>
				</div>
			{/if}
		</div>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}

	{#if mount === null && (part.retired_at ?? null) === null}
		<!-- One amber thing at a time: a due service comes first. -->
		<Button
			href={sheet('mount')}
			onclick={open('mount')}
			size={panel ? 'default' : 'lg'}
			variant={due === undefined ? 'default' : 'tonal'}
		>
			<PlusCircleIcon aria-hidden="true" />Mount on a bike
		</Button>
	{/if}

	{#if serviceable || (part.retired_at ?? null) === null}
		<!-- The panel is too narrow for icons next to the labels. -->
		<div class={cn('flex gap-2', panel && '[&_svg]:hidden')}>
			{#if serviceable}
				<Button
					href={sheet('service')}
					onclick={open('service')}
					variant="tonal"
					class={actionButton}
				>
					<WrenchIcon aria-hidden="true" />Service
				</Button>
			{/if}
			{#if mount !== null}
				<Button href={sheet('swap')} onclick={open('swap')} variant="tonal" class={actionButton}>
					<ArrowsLeftRightIcon aria-hidden="true" />Swap
				</Button>
				<Button
					href={sheet('unmount')}
					onclick={open('unmount')}
					variant="tonal"
					class={actionButton}
				>
					<MinusCircleIcon aria-hidden="true" />Unmount
				</Button>
			{:else}
				<Button
					href={sheet('retire')}
					onclick={open('retire')}
					variant="tonal"
					class={actionButton}
				>
					<ArchiveIcon aria-hidden="true" />Retire
				</Button>
			{/if}
		</div>
	{/if}

	{#if (part.retired_at ?? null) !== null}
		<Button variant="tonal" loading={restoring.busy} onclick={() => void restore()}>
			<ArrowCounterClockwiseIcon aria-hidden="true" />Back in stock
		</Button>
		{#if restoring.failure !== null}
			<FormError message={restoring.failure} />
		{/if}
	{/if}

	{#if !brief}
		{@render rest()}
	{/if}
{/snippet}

{#snippet rest()}
	<section aria-labelledby={`${idPrefix}ridden`} class="pt-1.5">
		<svelte:element this={panel ? 'h3' : 'h2'} id={`${idPrefix}ridden`} class={label}>
			Ridden on this part
		</svelte:element>
		<dl class="grid grid-cols-2 gap-segment *:flex *:flex-col-reverse *:bg-card *:px-4 *:py-3">
			<div class="rounded-l-xl rounded-r-xs">
				<dt class="text-small text-muted-foreground">
					{mount === null ? 'in total' : `mounted ${formatShortDate(mountedSince(mount), now)}`}
				</dt>
				<dd class={cn('font-semibold', panel ? 'text-lead' : 'text-figure')}>
					{formatDistance(part.usage.distance, units)}
				</dd>
			</div>
			<div class="rounded-l-xs rounded-r-xl">
				<dt class="text-small text-muted-foreground">moving</dt>
				<dd class={cn('font-semibold', panel ? 'text-lead' : 'text-figure')}>
					{formatHours(part.usage.moving_time)}
				</dd>
			</div>
		</dl>
	</section>

	{#if view.children.length > 0}
		<section aria-labelledby={`${idPrefix}mounted`} class="pt-1.5">
			<svelte:element this={panel ? 'h3' : 'h2'} id={`${idPrefix}mounted`} class={label}>
				Parts on it
			</svelte:element>
			<ul class="segments">
				{#each view.children as child (child.id)}
					<PartRow icon row={child} {units} depth={child.depth} {onselect} />
				{/each}
			</ul>
		</section>
	{/if}

	<section aria-labelledby={`${idPrefix}history`} class="pt-1.5">
		<svelte:element this={panel ? 'h3' : 'h2'} id={`${idPrefix}history`} class={label}>
			History
		</svelte:element>
		{#if view.history.length === 0}
			<p class="rounded-xl bg-card px-4 py-3 text-muted-foreground">Nothing logged yet.</p>
		{:else}
			<ol class="segments">
				{#each view.history as entry (entry.id)}
					{const current = $derived(entry.id === marked)}
					<li
						aria-current={current ? 'true' : undefined}
						class={cn(
							'flex min-h-12! overflow-hidden desktop:min-h-table-row!',
							current && 'bg-selected! font-medium'
						)}
					>
						{#if entry.service === null}
							<div class={historyRow}>{@render event(entry)}</div>
						{:else}
							<button
								type="button"
								class={[historyRow, 'cursor-pointer text-left -outline-offset-2 hover:bg-raised']}
								onclick={() => (correcting = entry.service)}
							>
								{@render event(entry)}
								<PencilSimpleIcon
									size={16}
									aria-label="Edit"
									class="flex-none text-muted-foreground"
								/>
							</button>
						{/if}
					</li>
				{/each}
			</ol>
		{/if}
	</section>

	{#if editable}
		<div class={cn('grid gap-2', panel ? 'grid-cols-2' : 'mt-2 grid-flow-col justify-start')}>
			<Button href={sheet('edit')} onclick={open('edit')} variant="tonal">
				<PencilSimpleIcon aria-hidden="true" />Edit part
			</Button>
			<Button href={sheet('delete')} onclick={open('delete')} variant="tonal">
				<TrashIcon aria-hidden="true" />Delete part
			</Button>
		</div>
	{/if}
{/snippet}

{#if correcting !== null}
	<EditServiceSheet service={correcting} partName={part.name} onclose={() => (correcting = null)} />
{/if}
