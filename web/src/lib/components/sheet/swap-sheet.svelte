<!--
	Swap part: pick the replacement from stock (same type, least ridden first);
	the old part goes to stock or is retired. Keeps km and history either way.
-->
<script lang="ts">
	import { ArrowsLeftRightIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { typeLabel } from '#lib/bike.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import type { Done } from '#lib/service.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Segmented from './segmented.svelte';
	import WhenField from './when-field.svelte';

	type Component = components['schemas']['Component'];
	type ComponentType = components['schemas']['ComponentType'];

	let {
		subject,
		stock,
		units,
		ondone
	}: {
		subject: {
			id: string;
			name: string;
			type: ComponentType;
			mounted: boolean;
		};
		stock: Component[];
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const name = $derived(typeLabel(subject.type).toLowerCase());

	// svelte-ignore state_referenced_locally
	let replacement: string | null = $state(stock[0]?.id ?? null);
	let goesTo: 'stock' | 'retired' = $state('stock');
	let when: string | null = $state(null);
	let saving = $state(false);
	let failure: string | null = $state(null);

	function about(part: Component): string {
		const maker = [part.brand, part.model].filter(Boolean).join(' ');
		const bought = part.purchased_at
			? `bought ${formatMonthYear(new Date(part.purchased_at))}`
			: '';
		return [maker, bought].filter(Boolean).join(', ') || 'In your stock';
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
				part: next.id,
				message:
					goesTo === 'retired'
						? `Swapped to ${next.name}, ${subject.name} retired`
						: `Swapped to ${next.name}`
			});
		} catch {
			failure = offline.detail ?? offline.title;
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#if !subject.mounted}
		<p class="px-4 text-muted-foreground">
			{subject.name} is in stock, so there is nothing to swap.
		</p>
	{:else}
		<fieldset>
			<legend class="mb-2 px-4 text-small font-medium text-muted-foreground">New part</legend>
			<div class="segments">
				{#each stock as part (part.id)}
					<label
						class="flex cursor-pointer items-center gap-3.5 px-4 py-2.5 -outline-offset-2 outline-ring hover:bg-raised has-focus-visible:outline-2"
					>
						<input
							type="radio"
							name="replacement"
							value={part.id}
							bind:group={replacement}
							class="size-5.5 flex-none appearance-none rounded-full border-2 border-muted-foreground outline-none checked:border-6 checked:border-foreground"
						/>
						<span class="min-w-0 flex-1">
							<span class="line-clamp-2 font-medium wrap-anywhere">{part.name}</span>
							<span class="block text-small text-muted-foreground">{about(part)}</span>
						</span>
						<span class="flex-none font-semibold">
							{part.usage.distance === 0 ? 'New' : formatDistance(part.usage.distance, units)}
						</span>
					</label>
				{:else}
					<p class="px-4 py-5 text-muted-foreground">No spare {name} in stock.</p>
				{/each}
			</div>
		</fieldset>

		{#if stock.length > 0}
			<div class="flex flex-col gap-2">
				<p class="px-4 text-small font-medium text-muted-foreground">The old part goes to</p>
				<Segmented
					label="The old part goes to"
					options={[
						{ value: 'stock', label: 'Stock' },
						{ value: 'retired', label: 'Retired' }
					]}
					bind:value={goesTo}
				/>
			</div>

			<div class="segments"><WhenField bind:value={when} /></div>
		{/if}

		{#if failure !== null}
			<FormError message={failure} />
		{/if}

		<div class="flex flex-col gap-2.5">
			<Button type="submit" size="lg" loading={saving} disabled={replacement === null}>
				<ArrowsLeftRightIcon aria-hidden="true" />Swap
			</Button>
			{#if stock.length > 0}
				<p class="text-center text-small text-muted-foreground">
					Both parts keep their distance and history
				</p>
			{/if}
		</div>
	{/if}
</form>
