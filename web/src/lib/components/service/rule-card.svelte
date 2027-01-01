<!--
	A service rule of a part. Opened, it lists the intervals it can use, the
	manufacturer's, ours and the user's own, and switches between them.
	`filled`: the most urgent job, in amber.
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { BellIcon, ClockClockwiseIcon, TrashIcon } from 'phosphor-svelte';
	import { mergeProps } from 'bits-ui';
	import { untrack } from 'svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { showDone } from './done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import IconHint from '#lib/components/ui/icon-hint.svelte';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import {
		ruleAction,
		ruleDetail,
		statusOf,
		taskTitle,
		type TaskAction
	} from '#lib/service/status.js';
	import { ruleInterval } from '#lib/service/texts.js';
	import {
		guidanceText,
		keepActive,
		newerGuidance,
		ruleChoices,
		ruleEvery,
		ruleScale,
		switchedText,
		undoChange,
		type IntervalSource
	} from '#lib/service/rule-card.js';
	import type { ProductInUse } from '#lib/service/products.js';
	import { removeRule } from '#lib/service/remove-rule.js';
	import { canPushBack } from '#lib/service/service.js';
	import { cn, type InPlace } from '#lib/utils.js';
	import CardHead from './card-head.svelte';
	import SourceChoices from './source-choices.svelte';
	import SourceMark from './source-mark.svelte';

	let {
		rule,
		partName,
		action,
		product = null,
		units,
		now,
		filled = false,
		log,
		pushBack,
		onown
	}: {
		rule: components['schemas']['ServiceRule'];
		partName: string;
		/** What settles the rule. */
		action: TaskAction;
		/** The wax or sealant that the last service put on. */
		product?: ProductInUse | null;
		units: UnitSystem;
		now: Date;
		filled?: boolean;
		/** Links to the forms, which may open in place. */
		log: { href: string } & InPlace;
		pushBack: { href: string } & InPlace;
		/** Sets or changes the user's own interval. */
		onown: () => void;
	} = $props();

	type Body = components['schemas']['UpdateRule'];

	const id = $props.id();
	let open = $state(false);
	/** Chosen, but not saved yet. */
	let chosen = $state<IntervalSource | null>(null);
	let failure = $state<string | null>(null);

	const status = $derived(statusOf(rule));
	const title = $derived(filled ? taskTitle(rule.kind, partName) : ruleAction(rule.kind));
	const scale = $derived(ruleScale(rule, now));
	const choices = $derived(ruleChoices(rule, units));
	const newer = $derived(newerGuidance(rule));
	const noted = $derived(rule.status.noted_dry);
	/** With a third button beside it, "Push back" is only its icon. */
	const canNote = $derived(rule.kind === 'wax' && noted === null);

	async function save(source: IntervalSource, body: Body): Promise<void> {
		if (chosen !== null) {
			return;
		}
		const before = untrack(() => rule);
		const path = { id: before.id };
		chosen = source;
		failure = null;
		const answer = await ask(api.PATCH('/v1/service-rules/{id}', { params: { path }, body }));
		if (answer.ok) {
			const undo = undoChange(before);
			showDone({
				message: switchedText(answer.data, units),
				undo:
					undo === null
						? undefined
						: () => api.PATCH('/v1/service-rules/{id}', { params: { path }, body: undo })
			});
			await refreshAll();
		} else {
			failure = answer.message;
		}
		chosen = null;
	}

	let noting = $state(false);

	/** The chain needs wax now, whatever the interval says. */
	async function noteDry(): Promise<void> {
		if (noting) {
			return;
		}
		noting = true;
		failure = null;
		const answer = await ask(
			api.POST('/v1/service-rules/{id}/dry-notes', { params: { path: { id: rule.id } } })
		);
		const note = answer.ok ? answer.data.status.noted_dry : null;
		if (note !== null) {
			showDone({
				message: `Noted at ${formatDistance(note.distance, units)}`,
				undo: () => api.DELETE('/v1/dry-notes/{id}', { params: { path: { id: note.id } } })
			});
			await refreshAll();
		} else if (!answer.ok) {
			failure = answer.message;
		}
		noting = false;
	}

	const use = (source: IntervalSource): Promise<void> => save(source, { interval_source: source });

	const muted = $derived(filled ? 'text-status-due-muted' : 'text-muted-foreground');
	/** The buttons beside the main one. */
	const second = $derived(
		filled ? 'bg-status-due/12 text-status-due hover:bg-status-due/20' : undefined
	);
	const strip = $derived(filled ? 'bg-status-due/12' : 'bg-raised');
</script>

{#snippet every()}
	<span class={cn('text-small', muted)}>
		<SourceMark source={rule.interval_source} />
		{ruleEvery(rule, units)}
		{#if rule.notify}
			<BellIcon
				size={14}
				weight="bold"
				role="img"
				aria-label="Email reminder on"
				class="ml-0.5 inline align-[-2px]"
			/>
		{/if}
	</span>
{/snippet}

<div
	class={cn(
		'flex flex-col overflow-hidden px-4 pt-2 pb-3.5',
		filled && 'bg-status-due-bg! pt-3 text-status-due'
	)}
>
	<CardHead
		icon={rule.kind}
		{title}
		{status}
		{scale}
		value={noted === null ? ruleDetail(rule, units, now) : 'Sounds dry'}
		{filled}
		controls={`${id}-more`}
		bind:open
	>
		{@render every()}
	</CardHead>

	{#if noted !== null}
		<p class={cn('mt-2.5 text-small', muted)}>
			Noted at {formatDistance(noted.distance, units)}, {formatShortDate(
				new Date(noted.noted_at),
				now
			)}
		</p>
	{/if}
	{#if open && product !== null}
		<p class={cn('mt-2.5 text-small wrap-anywhere', muted)}>
			{rule.kind === 'wax' ? 'On the chain' : 'In the tire'}:
			<span class={cn('font-semibold', filled ? 'text-status-due' : 'text-foreground')}>
				{product.name}
			</span>, since {formatShortDate(product.since, now)}
		</p>
	{/if}

	<div id={`${id}-more`} hidden={!open} class="-mx-2 mt-3.5">
		<SourceChoices
			{choices}
			active={chosen ?? rule.interval_source}
			label={`Interval for ${title}`}
			change="Change your own interval"
			{filled}
			onuse={(source: IntervalSource) => void use(source)}
			{onown}
		/>
	</div>

	{#if newer !== null}
		<div class={cn('mt-3.5 flex flex-col gap-2.5 rounded-lg p-3', strip)}>
			<p class="text-small">{guidanceText(newer, units)}</p>
			<div class="flex flex-wrap gap-2">
				<Button
					variant={filled ? 'due' : 'tonal'}
					class={cn('flex-1', !filled && 'bg-card')}
					disabled={chosen !== null}
					onclick={() => void use(newer.source)}
				>
					Use {ruleInterval(newer, units)}
				</Button>
				<Button
					variant="ghost"
					class={cn('flex-1', filled && 'text-status-due hover:bg-status-due/12')}
					disabled={chosen !== null}
					onclick={() => void save('own', keepActive(rule))}
				>
					Keep {ruleInterval(rule, units)}
				</Button>
			</div>
		</div>
	{/if}
	{#if failure !== null}
		<div class="mt-3"><FormError message={failure} /></div>
	{/if}

	{#if open || filled}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- resolved by the caller -->
		<div class="mt-3.5 flex gap-2">
			<Button
				{...log}
				variant={filled ? 'due' : 'tonal'}
				class="flex-1"
				aria-label={`${action.label}: ${taskTitle(rule.kind, partName)}`}
			>
				{action.label}
			</Button>
			{#if canNote}
				<Button
					variant="tonal"
					class={cn('px-4', second)}
					loading={noting}
					onclick={() => void noteDry()}
				>
					Sounds dry
				</Button>
			{/if}
			{#if canPushBack(rule)}
				{#if canNote}
					<IconHint text="Push back">
						{#snippet child(props)}
							<Button
								{...mergeProps(props, { ...pushBack })}
								variant="tonal"
								size="icon"
								aria-label="Push back"
								class={cn('desktop:rounded-full', second)}
							>
								<ClockClockwiseIcon aria-hidden="true" />
							</Button>
						{/snippet}
					</IconHint>
				{:else}
					<Button {...pushBack} variant="tonal" class={second}>Push back</Button>
				{/if}
			{/if}
		</div>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}
	{#if open}
		<Button
			variant="ghost"
			class={cn(
				'mt-1 w-full',
				filled ? 'text-status-due hover:bg-status-due/12' : 'text-muted-foreground'
			)}
			aria-label={`Remove reminder: ${taskTitle(rule.kind, partName)}`}
			disabled={chosen !== null}
			onclick={() => void removeRule(rule)}
		>
			<TrashIcon aria-hidden="true" />Remove reminder
		</Button>
	{/if}
</div>
