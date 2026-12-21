<!--
	Log service: what was done (type chips, the due one preselected), an
	optional measurement with a stepper, and for rules that may be pushed back
	a second tab "Checked, still ok" with presets in the rule's unit.
-->
<script lang="ts">
	import {
		ArrowsLeftRightIcon,
		CheckIcon,
		ClockClockwiseIcon,
		MinusIcon,
		PencilSimpleIcon,
		PlusIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/format.js';
	import { ruleDetail, statusOf } from '#lib/garage.js';
	import { formatMeasurement, measurementLabels, ruleTitle } from '#lib/part.js';
	import {
		canPushBack,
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
		sheetKinds,
		stepValue,
		stepperOf,
		type Done,
		type SheetKind
	} from '#lib/service.js';
	import Chips from './chips.svelte';
	import Segmented from './segmented.svelte';
	import WhenField from './when-field.svelte';

	type Component = components['schemas']['Component'];
	type ServiceRule = components['schemas']['ServiceRule'];
	type Wear = components['schemas']['Wear'];

	type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];

	let {
		subject,
		componentType,
		rules,
		stock,
		requested,
		units,
		ondone
	}: {
		subject: { id: string; type: string; wear: Wear[]; mounted: boolean };
		componentType: Pick<ComponentTypeEntry, 'service_kinds' | 'measurement' | 'measure_alone'>;
		rules: ServiceRule[];
		stock: Component[];
		requested: string | null;
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const now = new Date();
	const kinds = $derived(sheetKinds(componentType));
	// The preselection is read once; the user changes it from there.
	// svelte-ignore state_referenced_locally
	let kind: SheetKind = $state(defaultKind(kinds, rules, requested));
	let mode = $state<'serviced' | 'checked'>('serviced');

	const rule = $derived(rules.find((r) => r.kind === kind));
	const pushable = $derived(kind !== 'measure' && canPushBack(rule));
	const checking = $derived(pushable && mode === 'checked');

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

	let when: string | null = $state(null);

	// Push back.
	const presets = $derived(rule === undefined ? [] : deferralPresets(rule, units));
	let preset: number | 'custom' = $state(-1);
	let custom = $state('');
	let note = $state('');
	const amount = $derived.by(() => {
		if (rule === undefined) {
			return null;
		}
		if (preset === 'custom') {
			const n = Number.parseFloat(custom.replace(',', '.'));
			return Number.isFinite(n) && n > 0 ? customAmount(rule.push_back_unit, n, units) : null;
		}
		return presets[preset]?.amount ?? null;
	});
	const budget = $derived(rule === undefined ? null : deferralBudget(rule));
	const overBudget = $derived(amount !== null && budget !== null && amount > budget);

	$effect(() => {
		// Preselect the middle preset (or the first allowed) when the rule changes.
		const allowed = presets.findIndex((p, i) => i >= 1 && !p.disabled);
		preset = allowed === -1 ? presets.findIndex((p) => !p.disabled) : allowed;
	});

	let saving = $state(false);
	let failure: string | null = $state(null);

	function at(): string {
		return (when === null ? new Date() : new Date(when)).toISOString();
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		const measured = parseMeasurement(value);
		if (Number.isNaN(measured)) {
			failure = 'Enter the measurement as a number, e.g. 0.35.';
			return;
		}
		if (kind === 'measure' && measured === null) {
			failure = 'Enter what you measured.';
			return;
		}
		saving = true;
		try {
			const done = checking ? await pushBack() : await logService(measured);
			if (done !== null) {
				ondone(done);
			}
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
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
					measured_at: performedAt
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
				measurements:
					measurement === null || measured === null ? [] : [{ kind: measurement, value: measured }]
			}
		});
		if (result.data === undefined) {
			return fail(result);
		}
		const serviceId = result.data.id;
		const logged = `Logged ${kindLabel(kind).toLowerCase()}`;

		if (swap && spare !== undefined) {
			const swapped = await api.POST('/v1/components/{id}/replace', {
				params: { path: { id: subject.id } },
				body: { replacement_id: spare.id, at: performedAt }
			});
			if (swapped.data === undefined) {
				// The service is saved; say so and leave the sheet open for the swap.
				const problem = problemOf(swapped);
				failure = `${logged}, but the swap failed: ${problem.detail ?? problem.title}`;
				swap = false;
				return null;
			}
			return { message: `${logged} · now on ${spare.name}` };
		}
		return {
			message: logged,
			undo: () => api.DELETE('/v1/services/{id}', { params: { path: { id: serviceId } } })
		};
	}

	async function pushBack(): Promise<Done | null> {
		if (rule === undefined || amount === null) {
			failure = 'Pick how far to push it back.';
			return null;
		}
		const result = await api.POST('/v1/service-rules/{id}/deferrals', {
			params: { path: { id: rule.id } },
			body: { ...deferralBody(rule, amount), notes: note.trim() === '' ? null : note.trim() }
		});
		if (result.data === undefined) {
			return fail(result);
		}
		const id = result.data.id;
		const next = nextDue(rule, amount, units, now);
		return {
			message:
				rule.push_back_unit === 'days'
					? `Pushed back to ${next.value}`
					: `Pushed back · ${next.value} left`,
			undo: () => api.DELETE('/v1/service-rule-deferrals/{id}', { params: { path: { id } } })
		};
	}

	function fail(result: { error?: unknown; response: Response }): null {
		const problem = problemOf(result);
		failure = problem.detail ?? problem.title;
		return null;
	}
</script>

<form onsubmit={save} class="flex flex-col gap-4.5" novalidate>
	{#if pushable && rule !== undefined}
		<Segmented
			label="What you did"
			options={[
				{ value: 'serviced', label: 'Serviced' },
				{ value: 'checked', label: 'Checked, still ok' }
			]}
			bind:value={mode}
		/>
	{/if}

	{#if checking && rule !== undefined}
		{@const status = statusOf(rule)}
		<p class="flex flex-wrap items-center gap-2 text-small">
			{#if status !== 'ok'}<StatusChip {status} />{/if}
			<span class="text-muted-foreground">
				{ruleTitle(rule, units)} ·
				<span class="font-mono tabular-nums">{ruleDetail(rule, units, now)}</span>
			</span>
		</p>

		<fieldset class="flex flex-col gap-2">
			<legend class="mb-2 font-semibold">Push back by</legend>
			<Chips
				label="Push back by"
				options={[
					...presets.map((p, i) => ({ value: i, label: p.label, disabled: p.disabled })),
					{ value: 'custom' as const, label: 'Custom', ariaLabel: 'Custom', icon: PencilSimpleIcon }
				]}
				bind:value={preset}
			></Chips>
			{#if preset === 'custom'}
				<div class="flex items-center gap-2">
					<label for="custom" class="sr-only">
						Push back by, in {customUnit(rule.push_back_unit, units)}
					</label>
					<input
						id="custom"
						inputmode="decimal"
						bind:value={custom}
						placeholder="0"
						class="min-h-12 w-28 rounded-lg border-[1.5px] border-border-strong bg-background px-3 text-center font-mono text-lead font-bold tabular-nums"
					/>
					<span class="text-muted-foreground">{customUnit(rule.push_back_unit, units)}</span>
				</div>
			{/if}
			{#if budget !== null}
				<p class="text-small text-muted-foreground">
					Brakes can be pushed back by at most half an interval per cycle:
					<span class="font-mono tabular-nums">
						{rule.push_back_unit === 'distance'
							? formatDistance(budget, units)
							: rule.push_back_unit === 'days'
								? `${String(budget)} days`
								: `${String(Math.round(budget / 3600))} h`}
					</span>
					left.
				</p>
			{/if}
		</fieldset>

		{#if amount !== null && !overBudget}
			{@const next = nextDue(rule, amount, units, now)}
			<div class="flex items-center justify-between gap-3 rounded-lg border bg-card p-4">
				<span class="flex items-center gap-2.5 font-semibold">
					<ClockClockwiseIcon size={20} aria-hidden="true" />Next due
				</span>
				<span class="text-right">
					<span class="block font-mono text-title font-bold tabular-nums">{next.value}</span>
					<span class="text-small text-muted-foreground">{next.detail}</span>
				</span>
			</div>
		{/if}

		<div class="flex flex-col gap-1.5">
			<label for="note" class="font-semibold">Note (optional)</label>
			<input
				id="note"
				bind:value={note}
				placeholder="What did you check?"
				class="min-h-12 rounded-lg border-[1.5px] border-border-strong bg-background px-3"
			/>
		</div>
	{:else}
		<fieldset>
			<legend class="mb-2 font-semibold">What did you do?</legend>
			<Chips
				label="Service type"
				options={kinds.map((k) => ({ value: k, label: kindLabel(k) }))}
				bind:value={kind}
			/>
		</fieldset>
	{/if}

	{#if showMeasurement && measurement !== null}
		{@const stepper = stepperOf(measurement)}
		<div class="flex flex-col gap-1.5">
			<label for="measured" class="font-semibold">
				{measurementLabels[measurement]}{kind === 'measure' ? '' : ' (optional)'}
			</label>
			<div class="flex items-center gap-2">
				<button
					type="button"
					aria-label="Less"
					onclick={() => (value = stepValue(measurement, value, -1, latest?.value ?? null))}
					class="flex h-13 w-14 flex-none items-center justify-center rounded-lg border hover:bg-accent"
				>
					<MinusIcon size={20} aria-hidden="true" />
				</button>
				<input
					id="measured"
					inputmode="decimal"
					bind:value
					placeholder={latest === null
						? (0).toFixed(stepper.decimals)
						: latest.value.toFixed(stepper.decimals)}
					class="h-13 w-0 min-w-0 flex-1 rounded-lg border-[1.5px] border-border-strong bg-background text-center font-mono text-[1.5rem] font-bold tabular-nums placeholder:text-muted-foreground/60"
				/>
				<span class="w-6 text-muted-foreground">
					{measurement === 'chain_elongation' ? '%' : 'mm'}
				</span>
				<button
					type="button"
					aria-label="More"
					onclick={() => (value = stepValue(measurement, value, 1, latest?.value ?? null))}
					class="flex h-13 w-14 flex-none items-center justify-center rounded-lg border hover:bg-accent"
				>
					<PlusIcon size={20} aria-hidden="true" />
				</button>
			</div>
			{#if latest !== null}
				<p class="text-small text-muted-foreground">
					Last <span class="font-mono tabular-nums">
						{formatMeasurement(measurement, latest.value)}
					</span>
					·
					{formatShortDate(latest.at, now)}
				</p>
			{/if}
		</div>
	{/if}

	{#if spare !== undefined && !checking && kind !== 'measure'}
		<label
			class="flex min-h-11 cursor-pointer items-center justify-between gap-3 rounded-lg border bg-card p-4"
		>
			<span class="flex items-center gap-3">
				<ArrowsLeftRightIcon size={20} aria-hidden="true" />
				<span>
					<span class="block font-semibold">Swap to {spare.name}</span>
					<span class="text-small text-muted-foreground">
						In stock · <span class="font-mono tabular-nums">
							{formatDistance(spare.usage.distance, units)}
						</span>
					</span>
				</span>
			</span>
			<input type="checkbox" bind:checked={swap} class="size-6 accent-primary" />
		</label>
	{/if}

	{#if !checking}
		<WhenField bind:value={when} />
	{/if}

	{#if failure !== null}
		<p role="alert" class="flex items-start gap-2 text-small text-destructive">
			<WarningIcon size={16} weight="bold" aria-hidden="true" class="mt-0.5 flex-none" />{failure}
		</p>
	{/if}

	<button
		type="submit"
		disabled={saving || (checking && (amount === null || overBudget))}
		class="inline-flex min-h-13 items-center justify-center gap-2 rounded-lg bg-primary text-lead font-semibold text-primary-foreground hover:bg-primary/80 disabled:opacity-50"
	>
		{#if checking}
			<ClockClockwiseIcon size={20} aria-hidden="true" />Push back
		{:else}
			<CheckIcon size={20} aria-hidden="true" />Save
		{/if}
	</button>
</form>
