<!--
	Log service: what was done (the due kind preselected), an optional
	measurement, date and note. A second tab pushes a rule back once one is soon
	or due, whatever kind is chosen, with presets in the rule's unit.
-->
<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { ArrowsLeftRightIcon, ClockClockwiseIcon, MinusIcon, PlusIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { formatDistance, formatHours, formatShortDate, type UnitSystem } from '#lib/format.js';
	import { logLabels } from '#lib/garage.js';
	import { formatMeasurement, measurementLabels, ruleInterval } from '#lib/part.js';
	import {
		customAmount,
		customUnit,
		deferralBody,
		deferralBudget,
		deferralPresets,
		defaultKind,
		kindLabel,
		latestMeasurement,
		nextDue,
		parseMeasurement,
		ruleToPushBack,
		sheetKinds,
		stepValue,
		stepperOf,
		waxFormOf,
		type Done,
		type SheetKind
	} from '#lib/service.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { Waxes } from '#lib/part-action.js';
	import Chips from './chips.svelte';
	import DistanceRow from './distance-row.svelte';
	import NoteField from './note-field.svelte';
	import Segmented from './segmented.svelte';
	import WaxField from './wax-field.svelte';
	import WhenField from './when-field.svelte';

	type Component = components['schemas']['Component'];
	type ServiceRule = components['schemas']['ServiceRule'];
	type Wear = components['schemas']['Wear'];

	type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];

	/** The swap that goes with a service, once that is saved. */
	interface SwapStep {
		done: Done;
		at: string;
		spare: Component;
	}

	let {
		subject,
		componentType,
		rules,
		stock,
		waxes,
		requested,
		pushBack: checkedFirst = false,
		units,
		ondone
	}: {
		subject: { id: string; type: string; wear: Wear[]; mounted: boolean };
		componentType: Pick<ComponentTypeEntry, 'service_kinds' | 'measurement' | 'measure_alone'>;
		rules: ServiceRule[];
		stock: Component[];
		/** Only for parts that are waxed. */
		waxes: Waxes | null;
		requested: string | null;
		/** Starts on the "Push back" tab. */
		pushBack?: boolean;
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const now = new Date();
	const kinds = $derived(sheetKinds(componentType));
	// The preselection is read once; the user changes it from there.
	// svelte-ignore state_referenced_locally
	let kind: SheetKind = $state(defaultKind(kinds, rules, requested));
	let mode = $state<'serviced' | 'checked'>(untrack(() => (checkedFirst ? 'checked' : 'serviced')));

	const rule = $derived(rules.find((r) => r.kind === kind));
	const pushed = $derived(ruleToPushBack(kinds, rules, kind));
	const checking = $derived(pushed !== undefined && mode === 'checked');

	// Measurement field.
	const measurement = $derived(componentType.measurement ?? null);
	const latest = $derived(
		measurement === null ? null : latestMeasurement(subject.wear, measurement)
	);
	let value = $state('');
	const showMeasurement = $derived(measurement !== null && !checking);

	// Chain rotation: swap to the spare chain while logging the wax.
	const spare = $derived(subject.type === 'chain' && subject.mounted ? stock[0] : undefined);
	let swap = $state(false);
	/** The service is saved, but the swap after it failed: only that is left to do. */
	let logged = $state.raw<SwapStep | null>(null);
	onDestroy(() => {
		// Closed without the swap: the page behind does not know of the service yet.
		if (logged !== null) {
			void refreshAll();
		}
	});

	const lastWax = untrack(() => waxes?.catalog.find((item) => item.id === waxes.last));
	const usual = waxFormOf(lastWax) === null ? undefined : lastWax?.id;
	/** The catalog entry of the wax. */
	let product: string | undefined = $state(usual);

	let when: string | null = $state(null);

	// Push back.
	const presets = $derived(pushed === undefined ? [] : deferralPresets(pushed, units));
	let preset: number | 'custom' = $state(-1);
	let custom = $state('');
	let note = $state('');
	const amount = $derived.by(() => {
		if (pushed === undefined) {
			return null;
		}
		if (preset === 'custom') {
			const n = Number.parseFloat(custom.replace(',', '.'));
			return Number.isFinite(n) && n > 0 ? customAmount(pushed.push_back_unit, n, units) : null;
		}
		return presets[preset]?.amount ?? null;
	});
	const budget = $derived(pushed === undefined ? null : deferralBudget(pushed));
	const overBudget = $derived(amount !== null && budget !== null && amount > budget);

	$effect(() => {
		// Preselect the middle preset (or the first allowed) when the rule changes.
		const allowed = presets.findIndex((p, i) => i >= 1 && !p.disabled);
		preset = allowed === -1 ? presets.findIndex((p) => !p.disabled) : allowed;
	});

	const amountText = $derived.by(() => {
		if (pushed === undefined || amount === null) {
			return '';
		}
		return preset === 'custom'
			? `${custom.trim()} ${customUnit(pushed.push_back_unit, units)}`
			: (presets[preset]?.label ?? '');
	});

	function budgetText(of: ServiceRule, left: number): string {
		switch (of.push_back_unit) {
			case 'distance':
				return formatDistance(left, units);
			case 'moving_time':
				return formatHours(left);
			case 'days':
				return `${String(left)} days`;
		}
	}

	/** What saving does to the rule. */
	const hint = $derived.by(() => {
		const affected = checking ? pushed : rule;
		if (affected === undefined) {
			return '';
		}
		const name = kindLabel(affected.kind).toLowerCase();
		const interval = ruleInterval(affected, units);
		if (checking) {
			return `The ${name} interval stays at ${interval}`;
		}
		// Counted from an earlier date, part of the interval is already used up.
		return when === null ? `Next ${name} in ${interval}` : '';
	});

	let saving = $state(false);
	let failure: string | null = $state(null);

	function noteText(): string | null {
		return note.trim() === '' ? null : note.trim();
	}

	function at(): string {
		return (when === null ? new Date() : new Date(when)).toISOString();
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		// The field is hidden while pushing back.
		const measured = showMeasurement ? parseMeasurement(value) : null;
		if (Number.isNaN(measured)) {
			failure = 'Enter the measurement as a number, e.g. 0.35.';
			return;
		}
		if (!checking && kind === 'measure' && measured === null) {
			failure = 'Enter what you measured.';
			return;
		}
		saving = true;
		try {
			const done =
				logged !== null
					? await swapTo(logged)
					: checking
						? await pushBack()
						: await logService(measured);
			if (done !== null) {
				// Stays locked while the sheet closes, or a slow page behind it
				// would leave time to save twice.
				ondone(done);
				return;
			}
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}

	async function logService(measured: number | null): Promise<Done | null> {
		const performedAt = at();
		if (kind === 'measure') {
			if (measurement === null || measured === null) {
				return null;
			}
			const result = await api.POST('/v1/measurements', {
				body: {
					component_id: subject.id,
					kind: measurement,
					value: measured,
					measured_at: performedAt,
					notes: noteText()
				}
			});
			if (result.data === undefined) {
				return fail(result);
			}
			const id = result.data.id;
			return {
				message: `Measured ${formatMeasurement(measurement, measured)}`,
				undo: () => api.DELETE('/v1/measurements/{id}', { params: { path: { id } } })
			};
		}

		const result = await api.POST('/v1/services', {
			body: {
				component_id: subject.id,
				kind,
				performed_at: performedAt,
				product_id: kind === 'wax' ? (product ?? null) : null,
				notes: noteText(),
				measurements:
					measurement === null || measured === null ? [] : [{ kind: measurement, value: measured }]
			}
		});
		if (result.data === undefined) {
			return fail(result);
		}
		const serviceId = result.data.id;
		const done: Done = {
			message: `Logged ${kindLabel(kind).toLowerCase()}`,
			undo: () => api.DELETE('/v1/services/{id}', { params: { path: { id: serviceId } } })
		};
		return swap && spare !== undefined ? swapTo({ done, at: performedAt, spare }) : done;
	}

	/** Leaves the sheet open if only the swap is left to do: saving again must not log twice. */
	async function swapTo(step: SwapStep): Promise<Done | null> {
		const result = await api
			.POST('/v1/components/{id}/replace', {
				params: { path: { id: subject.id } },
				body: { replacement_id: step.spare.id, at: step.at }
			})
			.catch(() => null);
		if (result?.data === undefined) {
			const problem = result === null ? offline : problemOf(result);
			failure = `${step.done.message}, but the swap failed. ${problem.detail ?? problem.title}`;
			logged = step;
			return null;
		}
		logged = null;
		return { message: `${step.done.message}, now on ${step.spare.name}`, part: step.spare.id };
	}

	async function pushBack(): Promise<Done | null> {
		if (pushed === undefined || amount === null) {
			failure = 'Pick how far to push it back.';
			return null;
		}
		const result = await api.POST('/v1/service-rules/{id}/deferrals', {
			params: { path: { id: pushed.id } },
			body: { ...deferralBody(pushed, amount), notes: noteText() }
		});
		if (result.data === undefined) {
			return fail(result);
		}
		const id = result.data.id;
		const next = nextDue(pushed, amount, units, now);
		return {
			message:
				pushed.push_back_unit === 'days'
					? `Pushed back to ${next.value}`
					: `Pushed back, ${next.value} left`,
			undo: () => api.DELETE('/v1/service-rule-deferrals/{id}', { params: { path: { id } } })
		};
	}

	function fail(result: { error?: unknown; response: Response }): null {
		const problem = problemOf(result);
		failure = problem.detail ?? problem.title;
		return null;
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#if logged === null}
		{#if pushed !== undefined}
			<Segmented
				label="What you did"
				options={[
					{ value: 'serviced', label: 'Log service' },
					{ value: 'checked', label: 'Push back' }
				]}
				bind:value={mode}
			/>
		{/if}

		{#if checking && pushed !== undefined}
			<div class="flex flex-col gap-2">
				<p class="px-4 text-small font-medium text-muted-foreground">
					Still fine? Push the {kindLabel(pushed.kind).toLowerCase()} back by
				</p>
				<Chips
					label="Push back by"
					options={[
						...presets.map((p, i) => ({ value: i, label: p.label, disabled: p.disabled })),
						{ value: 'custom' as const, label: 'Other' }
					]}
					bind:value={preset}
				/>
				{#if preset === 'custom'}
					<div class="flex items-center gap-3 pt-1">
						<label for="custom" class="sr-only">
							Push back by, in {customUnit(pushed.push_back_unit, units)}
						</label>
						<Input
							id="custom"
							inputmode="decimal"
							bind:value={custom}
							placeholder="0"
							class="w-28 text-center text-lead font-semibold"
						/>
						<span class="text-muted-foreground">{customUnit(pushed.push_back_unit, units)}</span>
					</div>
				{/if}
				{#if budget !== null}
					<p class="px-4 text-small text-muted-foreground">
						Brakes can wait half an interval at most, {budgetText(pushed, budget)} left.
					</p>
				{/if}
			</div>

			<div class="segments">
				{#if amount !== null && !overBudget}
					{const next = $derived(nextDue(pushed, amount, units, now))}
					<p class="flex items-center gap-3.5 px-4 py-2.5">
						<ClockClockwiseIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="flex-1 font-medium">Due again</span>
						<span class="font-semibold">
							{pushed.push_back_unit === 'days' ? next.value : `in ${next.value}`}
						</span>
					</p>
				{/if}
				<NoteField bind:value={note} />
			</div>
		{:else}
			<div class="flex flex-col gap-2">
				<p class="px-4 text-small font-medium text-muted-foreground">What did you do?</p>
				<Chips
					label="Service type"
					options={kinds.map((k) => ({ value: k, label: kindLabel(k) }))}
					bind:value={kind}
				/>
			</div>
		{/if}

		{#if kind === 'wax' && waxes !== null && !checking}
			<WaxField catalog={waxes.catalog} {usual} bind:value={product} />
		{/if}

		{#if showMeasurement && measurement !== null}
			{const stepper = $derived(stepperOf(measurement))}
			<div class="flex flex-col gap-2">
				<label for="measured" class="px-4 text-small font-medium text-muted-foreground">
					{measurementLabels[measurement]}{kind === 'measure' ? '' : ' (optional)'}
				</label>
				<div class="flex items-center gap-2">
					<Button
						variant="tonal"
						size="icon"
						class="size-action desktop:size-action desktop:rounded-full"
						aria-label="Less"
						onclick={() => (value = stepValue(measurement, value, -1, latest?.value ?? null))}
					>
						<MinusIcon aria-hidden="true" />
					</Button>
					<Input
						id="measured"
						inputmode="decimal"
						bind:value
						placeholder={latest === null
							? (0).toFixed(stepper.decimals)
							: latest.value.toFixed(stepper.decimals)}
						class="w-0 flex-1 text-center text-figure font-semibold"
					/>
					<span class="w-6 text-muted-foreground">
						{measurement === 'chain_elongation' ? '%' : 'mm'}
					</span>
					<Button
						variant="tonal"
						size="icon"
						class="size-action desktop:size-action desktop:rounded-full"
						aria-label="More"
						onclick={() => (value = stepValue(measurement, value, 1, latest?.value ?? null))}
					>
						<PlusIcon aria-hidden="true" />
					</Button>
				</div>
				{#if latest !== null}
					<p class="px-4 text-small text-muted-foreground">
						Last {formatMeasurement(measurement, latest.value)}, {formatShortDate(latest.at, now)}
					</p>
				{/if}
			</div>
		{/if}

		{#if !checking}
			<div class="segments">
				<WhenField bind:value={when} />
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
							bind:checked={swap}
							class="size-5.5 flex-none accent-foreground"
						/>
					</label>
				{/if}
				<NoteField bind:value={note} />
			</div>
		{/if}
	{/if}

	{#if failure !== null}
		<FormError message={failure} />
	{/if}

	{#if logged !== null}
		{const { done, spare: other } = $derived(logged)}
		<div class="flex flex-col gap-2.5">
			<Button type="submit" size="lg" loading={saving}>Swap to {other.name}</Button>
			<Button
				variant="tonal"
				size="lg"
				disabled={saving}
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
			<Button
				type="submit"
				size="lg"
				loading={saving}
				disabled={checking && (amount === null || overBudget)}
			>
				{checking
					? `Push back ${amountText}`.trim()
					: kind === 'replace'
						? 'Save'
						: logLabels[kind]}
			</Button>
			{#if hint !== ''}
				<p class="text-center text-small text-muted-foreground">{hint}</p>
			{/if}
		</div>
	{/if}
</form>
