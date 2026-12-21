<!--
	Swap part: pick the replacement from stock (same type, least ridden first);
	the old part goes to stock or is retired. Keeps km and history either way.
-->
<script lang="ts">
	import { ArchiveIcon, ArrowsLeftRightIcon, PackageIcon, WarningIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { typeLabel } from '#lib/bike.js';
	import { StatusIcon } from '#lib/components/status/index.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import { ruleDetail, statusOf, worst, type Status } from '#lib/garage.js';
	import type { Done } from '#lib/service.js';
	import Segmented from './segmented.svelte';
	import WhenField from './when-field.svelte';

	type Component = components['schemas']['Component'];
	type ComponentType = components['schemas']['ComponentType'];
	type ServiceRule = components['schemas']['ServiceRule'];

	let {
		subject,
		bikeName,
		rules,
		stock,
		units,
		ondone
	}: {
		subject: {
			id: string;
			name: string;
			type: ComponentType;
			usage: { distance: number };
			mounted: boolean;
		};
		bikeName: string | null;
		rules: ServiceRule[];
		stock: Component[];
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const now = new Date();
	const status: Status = $derived(rules.map(statusOf).reduce(worst, 'ok'));
	const urgent = $derived(
		rules
			.filter((r) => statusOf(r) !== 'ok')
			.sort((a, b) => b.status.progress - a.status.progress)[0]
	);
	const where = $derived(
		[
			bikeName === null ? (subject.mounted ? 'Mounted' : 'In stock') : `On ${bikeName} now`,
			formatDistance(subject.usage.distance, units),
			urgent === undefined ? '' : ruleDetail(urgent, units, now)
		]
			.filter(Boolean)
			.join(' · ')
	);

	// svelte-ignore state_referenced_locally
	let replacement: string | null = $state(stock[0]?.id ?? null);
	let goesTo: 'stock' | 'retired' = $state('stock');
	let when: string | null = $state(null);
	let saving = $state(false);
	let failure: string | null = $state(null);

	function about(part: Component): string {
		if (part.usage.distance === 0) {
			return part.purchased_at
				? `New · bought ${formatMonthYear(new Date(part.purchased_at))}`
				: 'New';
		}
		return formatDistance(part.usage.distance, units);
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const next = stock.find((p) => p.id === replacement);
		if (next === undefined) {
			failure = 'Pick the part that goes on.';
			return;
		}
		failure = null;
		saving = true;
		try {
			const result = await api.POST('/v1/components/{id}/replace', {
				params: { path: { id: subject.id } },
				body: {
					replacement_id: next.id,
					at: (when === null ? new Date() : new Date(when)).toISOString(),
					retire: goesTo === 'retired'
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return;
			}
			ondone({
				message:
					goesTo === 'retired'
						? `Swapped to ${next.name} · ${subject.name} retired`
						: `Swapped to ${next.name}`
			});
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="flex flex-col gap-4.5" novalidate>
	<div class="flex items-center gap-2.5">
		<StatusIcon {status} />
		<p class="min-w-0 flex-1">
			<span class="block font-semibold">{subject.name}</span>
			<span class="text-small text-muted-foreground">{where}</span>
		</p>
	</div>

	{#if !subject.mounted}
		<p class="text-muted-foreground">
			{subject.name} is in stock. Mount it from the bike's part tree instead.
		</p>
	{:else}
		<fieldset class="flex flex-col gap-1.5">
			<legend
				class="mb-1.5 font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
			>
				Replace with · in your stock
			</legend>
			{#each stock as part (part.id)}
				<label
					class="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border bg-card p-4 has-checked:border-primary has-checked:ring-1 has-checked:ring-primary"
				>
					<input
						type="radio"
						name="replacement"
						value={part.id}
						bind:group={replacement}
						class="size-5 accent-primary"
					/>
					<span class="min-w-0 flex-1">
						<span class="block font-semibold">{part.name}</span>
						<span class="font-mono text-small text-muted-foreground tabular-nums">
							{about(part)}
						</span>
					</span>
				</label>
			{:else}
				<p class="rounded-lg border border-dashed border-border-strong p-4 text-muted-foreground">
					No spare {typeLabel(subject.type).toLowerCase()} in stock. Add one under Parts first.
				</p>
			{/each}
		</fieldset>

		<div class="flex flex-col gap-1.5">
			<p class="font-semibold">{subject.name} goes to</p>
			<Segmented
				label={`${subject.name} goes to`}
				options={[
					{ value: 'stock', label: 'Stock', icon: PackageIcon },
					{ value: 'retired', label: 'Retired', icon: ArchiveIcon }
				]}
				bind:value={goesTo}
			/>
			<p class="text-small text-muted-foreground">Keeps its km and history either way.</p>
		</div>

		<WhenField bind:value={when} />

		{#if failure !== null}
			<p role="alert" class="flex items-start gap-2 text-small text-destructive">
				<WarningIcon size={16} weight="bold" aria-hidden="true" class="mt-0.5 flex-none" />{failure}
			</p>
		{/if}

		<button
			type="submit"
			disabled={saving || replacement === null}
			class="inline-flex min-h-13 items-center justify-center gap-2 rounded-lg bg-primary text-lead font-semibold text-primary-foreground hover:bg-primary/80 disabled:opacity-50"
		>
			<ArrowsLeftRightIcon size={20} aria-hidden="true" />Swap
		</button>
	{/if}
</form>
