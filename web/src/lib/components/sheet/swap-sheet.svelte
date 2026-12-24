<!--
	Swap part: pick the replacement from stock (same type, least ridden first);
	the old part goes to stock or is retired. Keeps km and history either way.
-->
<script lang="ts">
	import { ArrowsLeftRightIcon, MagnifyingGlassIcon, PlusIcon, ScalesIcon } from 'phosphor-svelte';
	import { resolve } from '$app/paths';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { typeLabel } from '#lib/bike.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import type { Done } from '#lib/service.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { AddForm } from '#lib/part-action.js';
	import { placeKey } from '#lib/mounting.js';
	import { onPlainClick } from '#lib/utils.js';
	import RadioRow from './radio-row.svelte';
	import Segmented from './segmented.svelte';
	import DistanceRow from './distance-row.svelte';
	import WhenField from './when-field.svelte';

	type Component = components['schemas']['Component'];
	type ComponentType = components['schemas']['ComponentType'];

	let {
		subject,
		stock,
		units,
		ondone,
		onadd
	}: {
		subject: {
			id: string;
			name: string;
			type: ComponentType;
			mount: components['schemas']['CurrentMount'] | null;
		};
		stock: Component[];
		units: UnitSystem;
		ondone: (done: Done) => void;
		/** Opens the form for a new part in place instead of its page. */
		onadd?: (form: AddForm) => void;
	} = $props();

	// The new part takes this one's place, so the form does not ask for one.
	const adding = $derived(
		new URLSearchParams({
			type: subject.type,
			parent: subject.mount?.parent_id ?? '',
			slot: subject.mount?.slot ?? '',
			fresh: '1'
		}).toString()
	);
	function add(): void {
		onadd?.({
			action: 'add',
			type: subject.type,
			place: subject.mount === null ? null : placeKey(subject.mount.parent_id, subject.mount.slot),
			fresh: true
		});
	}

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
	{#if subject.mount === null}
		<p class="px-4 text-muted-foreground">
			{subject.name} is in stock, so there is nothing to swap.
		</p>
	{:else}
		<fieldset>
			<legend class="mb-2 px-4 text-small font-medium text-muted-foreground">New part</legend>
			<div class="segments">
				{#each stock as part (part.id)}
					<RadioRow
						name="replacement"
						value={part.id}
						bind:group={replacement}
						title={part.name}
						note={about(part)}
						figure={part.usage.distance === 0 ? 'New' : formatDistance(part.usage.distance, units)}
					/>
				{:else}
					<p class="px-4 py-5 text-muted-foreground">No spare {name} in stock.</p>
				{/each}
				<!-- eslint-disable svelte/no-navigation-without-resolve -- the path is resolve()d -->
				<a
					href={`${resolve('/(app)/parts/new')}?${adding}`}
					data-sveltekit-replacestate
					onclick={onadd && onPlainClick(add)}
					class="flex items-center gap-3.5 px-4 py-2.5 font-medium -outline-offset-2 hover:bg-raised"
				>
					<!-- eslint-enable svelte/no-navigation-without-resolve -->
					<PlusIcon size={22} aria-hidden="true" class="flex-none" />Add a new {name}
				</a>
				<ComingSoonRow icon={MagnifyingGlassIcon} title="Find in the catalog" />
				{#if stock.length > 0}
					<ComingSoonRow icon={ScalesIcon} title="Compare old and new" />
				{/if}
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

			<div class="segments"><WhenField bind:value={when} /><DistanceRow /></div>
		{/if}

		{#if failure !== null}
			<FormError message={failure} />
		{/if}

		{#if stock.length > 0}
			<div class="flex flex-col gap-2.5">
				<Button type="submit" size="lg" loading={saving}>
					<ArrowsLeftRightIcon aria-hidden="true" />Swap
				</Button>
				<p class="text-center text-small text-muted-foreground">
					Both parts keep their distance and history
				</p>
			</div>
		{/if}
	{/if}
</form>
