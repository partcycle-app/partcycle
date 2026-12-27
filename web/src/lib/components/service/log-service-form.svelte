<!--
  Log service: what was done, an optional measurement, the day and a note. A
  waxed chain can be swapped for a spare in the same step.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { ArrowsLeftRightIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import WhenField from '#lib/components/day/when-field.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Chips from '#lib/components/ui/chips.svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import NoteField from '#lib/components/ui/note-field.svelte';
	import type { Waxes } from '#lib/service/products.js';
	import {
		kindLabel,
		noteText,
		parseMeasurement,
		type ServiceDraft,
		type SheetKind,
		type SwapStep
	} from '#lib/service/service.js';
	import { logLabels } from '#lib/service/status.js';
	import { formatMeasurement, ruleInterval } from '#lib/service/texts.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import DistanceRow from './distance-row.svelte';
	import MeasurementField from './measurement-field.svelte';
	import WaxField from './wax-field.svelte';

	type Schemas = components['schemas'];

	/** What is typed belongs to the sheet: it stays while the other tab is open. */
	let {
		subject,
		kinds,
		measurement,
		rules,
		spare,
		waxes,
		usualWax,
		units,
		now,
		kind = $bindable(),
		note = $bindable(),
		draft = $bindable(),
		logged = $bindable(),
		ondone
	}: {
		subject: { id: string; wear: Schemas['Wear'][]; mounted: boolean };
		kinds: SheetKind[];
		/** What is measured on the part, if anything. */
		measurement: Schemas['MeasurementKind'] | null;
		rules: Schemas['ServiceRule'][];
		/** The chain to swap to. */
		spare: Schemas['Component'] | undefined;
		/** Only for parts that are waxed. */
		waxes: Waxes | null;
		usualWax: string | undefined;
		units: UnitSystem;
		now: Date;
		kind: SheetKind;
		note: string;
		draft: ServiceDraft;
		/** The service is saved, but the swap after it failed: only that is left to do. */
		logged: SwapStep | null;
		ondone: (done: Done) => void;
	} = $props();

	onDestroy(() => {
		// Closed without the swap: the page behind does not know of the service yet.
		if (logged !== null) {
			void refreshAll();
		}
	});

	const hint = $derived.by(() => {
		const rule = rules.find((r) => r.kind === kind);
		// Counted from an earlier date, part of the interval is already used up.
		return rule === undefined || draft.when !== null
			? ''
			: `Next ${kindLabel(rule.kind).toLowerCase()} in ${ruleInterval(rule, units)}`;
	});

	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			const measured = measurement === null ? null : parseMeasurement(draft.measured);
			if (Number.isNaN(measured)) {
				return 'Enter the measurement as a number, e.g. 0.35.';
			}
			const done = logged === null ? await log(measured) : await swapTo(logged);
			if (typeof done === 'string') {
				return done;
			}
			ondone(done);
			return null;
		});
	}

	/** What was logged, or why it was not. */
	async function log(measured: number | null): Promise<Done | string> {
		const performedAt = (draft.when === null ? new Date() : new Date(draft.when)).toISOString();
		if (kind === 'measure') {
			if (measurement === null || measured === null) {
				return 'Enter what you measured.';
			}
			const answer = await ask(
				api.POST('/v1/measurements', {
					body: {
						component_id: subject.id,
						kind: measurement,
						value: measured,
						measured_at: performedAt,
						notes: noteText(note)
					}
				})
			);
			if (!answer.ok) {
				return answer.message;
			}
			const { id } = answer.data;
			return {
				message: `Measured ${formatMeasurement(measurement, measured)}`,
				undo: () => api.DELETE('/v1/measurements/{id}', { params: { path: { id } } })
			};
		}

		const answer = await ask(
			api.POST('/v1/services', {
				body: {
					component_id: subject.id,
					kind,
					performed_at: performedAt,
					product_id: kind === 'wax' ? (draft.product ?? null) : null,
					notes: noteText(note),
					measurements:
						measurement === null || measured === null
							? []
							: [{ kind: measurement, value: measured }]
				}
			})
		);
		if (!answer.ok) {
			return answer.message;
		}
		const { id } = answer.data;
		const done: Done = {
			message: `Logged ${kindLabel(kind).toLowerCase()}`,
			undo: () => api.DELETE('/v1/services/{id}', { params: { path: { id } } })
		};
		return draft.swap && spare !== undefined ? swapTo({ done, at: performedAt, spare }) : done;
	}

	/** Leaves the sheet open if only the swap is left to do: saving again must not log twice. */
	async function swapTo(step: SwapStep): Promise<Done | string> {
		const answer = await ask(
			api.POST('/v1/components/{id}/replace', {
				params: { path: { id: subject.id } },
				body: { replacement_id: step.spare.id, at: step.at }
			})
		);
		if (!answer.ok) {
			logged = step;
			return `${step.done.message}, but the swap failed. ${answer.message}`;
		}
		logged = null;
		return { message: `${step.done.message}, now on ${step.spare.name}`, part: step.spare.id };
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#if logged === null}
		<div class="flex flex-col gap-2">
			<p class="px-4 text-small font-medium text-muted-foreground">What did you do?</p>
			<Chips
				label="Service type"
				options={kinds.map((k) => ({ value: k, label: kindLabel(k) }))}
				bind:value={kind}
			/>
		</div>

		{#if kind === 'wax' && waxes !== null}
			<WaxField catalog={waxes.catalog} usual={usualWax} bind:value={draft.product} />
		{/if}

		{#if measurement !== null}
			<MeasurementField
				{measurement}
				wear={subject.wear}
				optional={kind !== 'measure'}
				{now}
				bind:value={draft.measured}
			/>
		{/if}

		<div class="segments">
			<WhenField bind:value={draft.when} />
			{#if subject.mounted}<DistanceRow />{/if}
			{#if spare !== undefined && kind !== 'measure'}
				<label class="flex cursor-pointer items-center gap-3.5 px-4 py-2.5 hover:bg-raised">
					<ArrowsLeftRightIcon size={24} aria-hidden="true" class="flex-none" />
					<span class="min-w-0 flex-1">
						<span class="block font-medium">Swap to {spare.name}</span>
						<span class="block text-small text-muted-foreground">
							In stock, {spare.usage.distance === 0
								? 'new'
								: `${formatDistance(spare.usage.distance, units)} ridden`}
						</span>
					</span>
					<input
						type="checkbox"
						bind:checked={draft.swap}
						class="size-5.5 flex-none accent-foreground"
					/>
				</label>
			{/if}
			<NoteField bind:value={note} />
		</div>
	{/if}

	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}

	{#if logged !== null}
		{const { done, spare: other } = $derived(logged)}
		<div class="flex flex-col gap-2.5">
			<Button type="submit" size="lg" loading={saving.busy}>Swap to {other.name}</Button>
			<Button
				variant="tonal"
				size="lg"
				disabled={saving.busy}
				onclick={() => {
					logged = null;
					ondone(done);
				}}
			>
				Keep the old chain on
			</Button>
		</div>
	{:else}
		<div class="flex flex-col gap-2.5">
			<Button type="submit" size="lg" loading={saving.busy}>
				{kind === 'replace' ? 'Save' : logLabels[kind]}
			</Button>
			{#if hint !== ''}
				<p class="text-center text-small text-muted-foreground">{hint}</p>
			{/if}
		</div>
	{/if}
</form>
