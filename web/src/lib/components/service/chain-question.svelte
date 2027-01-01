<!--
	Asked once a waxing is saved: how the chain was before, which tells how long
	the last wax really held. An answer closes it. Nothing is lost by skipping it
	or by leaving: the waxing is saved, and its toast still comes.
-->
<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { CaretRightIcon, CheckIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import {
		askText,
		conditions,
		waxedText,
		type ChainCondition,
		type ChainQuestion
	} from '#lib/service/chain-condition.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import { showDone } from './done.js';
	import WetRow from './wet-row.svelte';

	let {
		question,
		done,
		units,
		ondone
	}: {
		question: ChainQuestion;
		/** What the form handed back. */
		done: Done;
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const now = new Date();
	const waxed = $derived(waxedText(question, units, now));
	const preset = untrack((): ChainCondition | null =>
		question.noted === null ? null : 'getting_dry'
	);
	let wet = $state(false);
	const saving = new Saving();
	let finished = false;

	function finish(): void {
		if (!finished) {
			finished = true;
			ondone(done);
		}
	}

	onDestroy(() => {
		// Left with Escape or the way back.
		if (!finished) {
			finished = true;
			showDone(done);
			void refreshAll();
		}
	});

	async function answer(condition: ChainCondition | null): Promise<void> {
		await saving.submit(async () => {
			const saved = await ask(
				api.PATCH('/v1/services/{id}', {
					params: { path: { id: question.serviceId } },
					body: { condition_before: condition, wet_before: wet }
				})
			);
			if (!saved.ok) {
				return saved.message;
			}
			finish();
			return null;
		});
	}

	const something = $derived(preset !== null || wet);
</script>

<div class="flex flex-col gap-3">
	<div class="px-4 text-small text-muted-foreground">
		<p class="wrap-anywhere">
			{waxed.lead}
			{#if waxed.name !== ''}<span class="font-semibold text-foreground">
					{waxed.name}
				</span>{waxed.end}{/if}
		</p>
		{#if question.noted !== null}
			<p class="mt-1">
				You noted this at {formatDistance(question.noted.distance, units)}, {formatShortDate(
					question.noted.at,
					now
				)}
			</p>
		{/if}
	</div>
	<WetRow bind:checked={wet} />
	<div class="segments" role="group" aria-label={askText}>
		{#each conditions as { value, label, note } (value)}
			<button
				type="button"
				aria-pressed={preset === null ? undefined : value === preset}
				disabled={saving.busy}
				onclick={() => void answer(value)}
				class={[
					'flex min-h-row-dense w-full cursor-pointer items-center gap-3 px-4 py-2 text-left -outline-offset-2 hover:bg-raised',
					value === preset && 'bg-selected'
				]}
			>
				<span class="min-w-0 flex-1">
					<span class="block font-medium">{label}</span>
					<span class="block text-small text-muted-foreground">{note}</span>
				</span>
				{#if value === preset}
					<CheckIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
				{:else}
					<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
				{/if}
			</button>
		{/each}
	</div>
	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<Button
		variant="tonal"
		class="w-full"
		loading={saving.busy}
		onclick={() => {
			if (something) {
				void answer(preset);
			} else {
				finish();
			}
		}}
	>
		{something ? 'Done' : 'Skip'}
	</Button>
</div>
