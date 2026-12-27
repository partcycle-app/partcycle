<!--
	Mount a part from stock: pick the bike (and the wheel or side). What hangs
	there comes off and goes to stock or is retired.
-->
<script lang="ts">
	import { PlusCircleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { typeLabel } from '#lib/parts/labels.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import { mountAt, type MountPlace } from '#lib/parts/mounting.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import PlaceFields from './place-fields.svelte';
	import RadioRow from '#lib/components/ui/radio-row.svelte';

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
	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const to = place;
		if (to === null) {
			return;
		}
		await saving.submit(async () => {
			const at = (when === null ? new Date() : new Date(when)).toISOString();
			const failure = await mountAt(subject.id, to, at, goesTo === 'retired');
			if (failure === null) {
				ondone({ message: `${subject.name} mounted on ${to.bike.name}` });
			}
			return failure;
		});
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
		{#if saving.failure !== null}
			<FormError message={saving.failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving.busy}>
			<PlusCircleIcon aria-hidden="true" />Mount on {place.bike.name}
		</Button>
	{/if}
</form>
