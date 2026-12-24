<!--
	Mount a part from stock: pick the bike (and the wheel or side). What hangs
	there comes off and goes to stock or is retired.
-->
<script lang="ts">
	import { PlusCircleIcon } from 'phosphor-svelte';
	import { offline } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { typeLabel } from '#lib/bike.js';
	import { formatDistance, type UnitSystem } from '#lib/format.js';
	import { mountAt, type MountPlace } from '#lib/mounting.js';
	import type { Done } from '#lib/service.js';
	import PlaceFields from './place-fields.svelte';
	import RadioRow from './radio-row.svelte';

	let {
		subject,
		places,
		units,
		ondone
	}: {
		subject: {
			id: string;
			name: string;
			type: components['schemas']['ComponentType'];
			mount: components['schemas']['CurrentMount'] | null;
		};
		places: MountPlace[];
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const name = $derived(typeLabel(subject.type).toLowerCase());

	// svelte-ignore state_referenced_locally
	let chosen: string | null = $state(
		(places.find((p) => p.current === null) ?? places[0])?.key ?? null
	);
	const place = $derived(places.find((p) => p.key === chosen) ?? null);
	let goesTo: 'stock' | 'retired' = $state('stock');
	let when: string | null = $state(null);
	let saving = $state(false);
	let failure: string | null = $state(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (place === null) {
			return;
		}
		failure = null;
		saving = true;
		try {
			const at = (when === null ? new Date() : new Date(when)).toISOString();
			failure = await mountAt(subject.id, place, at, goesTo === 'retired');
		} catch {
			failure = offline.detail ?? offline.title;
		}
		if (failure !== null) {
			saving = false;
			return;
		}
		// Stays locked while the sheet closes and the page behind it loads.
		ondone({ message: `${subject.name} mounted on ${place.bike.name}` });
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#if subject.mount !== null}
		<p class="px-4 text-muted-foreground">{subject.name} is already mounted.</p>
	{:else if place === null}
		<p class="px-4 text-muted-foreground">None of your bikes has a place for a {name}.</p>
	{:else}
		<fieldset>
			<legend class="mb-2 px-4 text-small font-medium text-muted-foreground">On which bike?</legend>
			<div class="segments">
				{#each places as option (option.key)}
					<RadioRow
						name="place"
						value={option.key}
						bind:group={chosen}
						title={option.label}
						note={option.current === null ? `No ${name} yet` : `Replaces ${option.current.name}`}
						figure={option.current === null
							? undefined
							: `${formatDistance(option.current.distance, units)} ridden`}
					/>
				{/each}
			</div>
		</fieldset>
		<PlaceFields {place} bind:goesTo bind:when />
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving}>
			<PlusCircleIcon aria-hidden="true" />Mount on {place.bike.name}
		</Button>
	{/if}
</form>
