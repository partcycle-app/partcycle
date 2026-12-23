<!--
	Swap part: pick the replacement from stock (same type, least ridden first);
	the old part goes to stock or is retired. Keeps km and history either way.
-->
<script lang="ts">
	import { ArchiveIcon, ArrowsLeftRightIcon, PackageIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { typeLabel } from '#lib/bike.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import { ruleDetail, statusOf, worst, type Status } from '#lib/garage.js';
	import type { Done } from '#lib/service.js';
	import { Button } from '#lib/components/ui/button/index.js';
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
			`${formatDistance(subject.usage.distance, units)} ridden`
		].join(', ')
	);
	const left = $derived(urgent === undefined ? undefined : ruleDetail(urgent, units, now));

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
				saving = false;
				return;
			}
			// Stays locked while the sheet closes and the page behind it loads.
			ondone({
				message:
					goesTo === 'retired'
						? `Swapped to ${next.name} · ${subject.name} retired`
						: `Swapped to ${next.name}`
			});
		} catch {
			failure = offline.detail ?? offline.title;
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<p class="flex flex-wrap items-center gap-x-3 gap-y-1 px-2 text-small text-muted-foreground">
		{where}<StatusChip {status} label={left} />
	</p>

	{#if !subject.mounted}
		<p class="text-muted-foreground">
			{subject.name} is in stock. Mount it from the bike's part tree instead.
		</p>
	{:else}
		<fieldset>
			<legend class="mb-2 px-2 text-small font-medium text-muted-foreground">
				Replace with, from your stock
			</legend>
			<div class="segments">
				{#each stock as part (part.id)}
					<label
						class="flex cursor-pointer items-center gap-3.5 px-4 py-2.5 -outline-offset-2 outline-muted-foreground hover:bg-raised has-checked:outline-2"
					>
						<input
							type="radio"
							name="replacement"
							value={part.id}
							bind:group={replacement}
							class="size-5.5 flex-none accent-foreground"
						/>
						<span class="min-w-0 flex-1">
							<span class="block font-medium">{part.name}</span>
							<span class="text-small text-muted-foreground">
								{about(part)}
							</span>
						</span>
					</label>
				{:else}
					<p class="p-4 text-muted-foreground">
						No spare {typeLabel(subject.type).toLowerCase()} in stock. Add one under Parts first.
					</p>
				{/each}
			</div>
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
			<FormError message={failure} />
		{/if}

		<Button type="submit" size="lg" loading={saving} disabled={replacement === null}>
			<ArrowsLeftRightIcon aria-hidden="true" />Swap
		</Button>
	{/if}
</form>
