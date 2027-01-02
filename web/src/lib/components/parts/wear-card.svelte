<!--
	What is measured on a part, and when it counts as worn. Opened, it lists
	the limits it can use, the manufacturer's, ours and the user's own, and
	switches between them. `filled`: worn out, in amber.
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { RulerIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { typeLabel } from '#lib/parts/labels.js';
	import { wearRow } from '#lib/parts/part.js';
	import type { IntervalSource } from '#lib/service/rule-card.js';
	import { taskTitle } from '#lib/service/status.js';
	import {
		activeLimit,
		limitChoices,
		limitScale,
		limitText,
		undoLimit
	} from '#lib/service/wear-limit.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { cn, type InPlace } from '#lib/utils.js';
	import CardHead from '#lib/components/service/card-head.svelte';
	import { showDone } from '#lib/components/service/done.js';
	import SourceChoices from '#lib/components/service/source-choices.svelte';
	import SourceLink from '#lib/components/service/source-link.svelte';

	type Schemas = components['schemas'];

	let {
		part,
		wear,
		units,
		now,
		dense = false,
		filled = false,
		measure,
		swap,
		onown
	}: {
		part: Schemas['ComponentDetail'];
		wear: Schemas['Wear'];
		units: UnitSystem;
		now: Date;
		/** In a pane. */
		dense?: boolean;
		filled?: boolean;
		/** Links to the forms, which may open in place. */
		measure: { href: string } & InPlace;
		/** `null` for a part that is on no bike. */
		swap: ({ href: string } & InPlace) | null;
		/** Sets or changes the user's own limit. */
		onown: () => void;
	} = $props();

	const id = $props.id();
	let open = $state(false);
	/** Chosen, but not saved yet. */
	let chosen = $state<IntervalSource | null>(null);
	let failure = $state<string | null>(null);

	const retired = $derived(part.retired_at !== null);
	const row = $derived(wearRow(wear, now));
	// Nothing is due on a part that is gone.
	const status = $derived(retired ? 'ok' : row.status);
	const title = $derived(filled ? taskTitle('replace', part.name) : row.label);
	const scale = $derived(limitScale(wear));
	const choices = $derived(limitChoices(wear, { ridden: part.usage.distance, units, now, dense }));
	const source = $derived(activeLimit(wear)?.source_url ?? null);

	async function use(to: IntervalSource): Promise<void> {
		if (chosen !== null) {
			return;
		}
		const path = { id: part.id, kind: wear.kind };
		const undo = undoLimit(wear);
		chosen = to;
		failure = null;
		const answer = await ask(
			api.PATCH('/v1/components/{id}/wear-limits/{kind}', {
				params: { path },
				body: { source: to }
			})
		);
		if (answer.ok) {
			showDone({
				message: limitText(answer.data),
				undo: () =>
					api.PATCH('/v1/components/{id}/wear-limits/{kind}', { params: { path }, body: undo })
			});
			await refreshAll();
		} else {
			failure = answer.message;
		}
		chosen = null;
	}
</script>

<div
	class={cn(
		'flex flex-col overflow-hidden px-4 pt-2 pb-3.5',
		filled && 'bg-status-due-bg! pt-3 text-status-due'
	)}
>
	<CardHead
		icon={filled ? 'replace' : 'measure'}
		{title}
		{status}
		{scale}
		value={row.value}
		{filled}
		controls={`${id}-more`}
		bind:open
	>
		<span class={cn('text-small', filled ? 'text-status-due-muted' : 'text-muted-foreground')}>
			{row.note}
		</span>
	</CardHead>

	{#if open && row.measured !== null}
		<p
			class={cn(
				'mt-2.5 flex items-center gap-1.5 text-small',
				filled ? 'text-status-due-muted' : 'text-muted-foreground'
			)}
		>
			<RulerIcon size={16} weight="bold" aria-hidden="true" class="flex-none" />
			Last measured {row.measured}
		</p>
	{/if}

	<div id={`${id}-more`} hidden={!open} class="-mx-2 mt-3.5">
		<SourceChoices
			{choices}
			active={chosen ?? wear.limit_source}
			label={`Limit for ${row.label.toLowerCase()}`}
			change="Change your own limit"
			{filled}
			onuse={(to: IntervalSource) => void use(to)}
			{onown}
		/>
		{#if source !== null}
			<SourceLink url={source} {filled} />
		{/if}
	</div>

	{#if failure !== null}
		<div class="mt-3"><FormError message={failure} /></div>
	{/if}

	{#if (open || filled) && !retired}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- resolved by the caller -->
		<div class="mt-3.5 flex gap-2">
			{#if filled && swap !== null}
				<Button {...swap} variant="due" class="flex-1">
					Swap {typeLabel(part.type).toLowerCase()}
				</Button>
			{/if}
			<Button
				{...measure}
				variant="tonal"
				class={cn(
					filled && 'bg-status-due/12 text-status-due hover:bg-status-due/20',
					(!filled || swap === null) && 'flex-1'
				)}
				aria-label={`Measure ${part.name}`}
			>
				Measure
			</Button>
		</div>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}
</div>
