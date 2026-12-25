<!--
	Renames a bike and sets or changes its type. Its parts, reminders and rides
	stay as they are; the type decides the drawing and whether there is a rear
	shock.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { bikeTypes, type BikeType } from '#lib/bike-type.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import BikeTypeCard from '#lib/components/bike/bike-type-card.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { Done } from '#lib/service.js';
	import Sheet from './sheet.svelte';

	let {
		bike,
		ondone,
		onclose
	}: {
		bike: components['schemas']['BikeDetail'];
		ondone: (done: Done) => Promise<void>;
		onclose: () => void;
	} = $props();

	let name = $state(untrack(() => bike.name));
	let nameError = $state<string | null>(null);
	let picked = $state<BikeType | null>(null);
	const chosen = $derived(picked ?? bike.bike_type ?? null);
	let saving = $state(false);
	let failure = $state<string | null>(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (saving) {
			return;
		}
		failure = null;
		nameError = name.trim() === '' ? 'Give the bike a name.' : null;
		if (nameError !== null) {
			return;
		}
		saving = true;
		try {
			const result = await api.PATCH('/v1/bikes/{id}', {
				params: { path: { id: bike.id } },
				body: { name: name.trim(), bike_type: chosen }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure =
					problem.code === 'slot_in_use'
						? 'Only full suspension bikes have a rear shock. Unmount it first, then change the type.'
						: (problem.detail ?? problem.title);
				return;
			}
			await ondone({ message: `${result.data.name} saved` });
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}
</script>

<Sheet title="Edit bike" subtitle={bike.name} label={`Edit ${bike.name}`} {onclose}>
	<form onsubmit={save} class="flex flex-col gap-5" novalidate>
		<div class="flex flex-col gap-2">
			<div class="segments">
				<label
					class="flex cursor-text items-center gap-4 px-4 -outline-offset-2 outline-ring focus-within:outline-2"
				>
					<span class="font-medium">Name</span>
					<input
						autocomplete="off"
						maxlength={200}
						bind:value={name}
						aria-invalid={nameError === null ? undefined : true}
						aria-describedby={nameError === null ? undefined : 'edit-bike-name-error'}
						class="min-w-0 flex-1 self-stretch bg-transparent text-right font-semibold outline-none"
					/>
				</label>
			</div>
			{#if nameError !== null}
				<div class="px-4"><FormError id="edit-bike-name-error" message={nameError} /></div>
			{/if}
		</div>
		<fieldset>
			<legend class="px-4 pb-2 text-small font-medium text-muted-foreground">Type</legend>
			<div class="grid grid-cols-2 gap-2">
				{#each bikeTypes as { type, label } (type)}
					<BikeTypeCard
						name="bike-type"
						value={type}
						{type}
						title={label}
						checked={chosen === type}
						onchoose={() => (picked = type)}
					/>
				{/each}
			</div>
		</fieldset>
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving}>
			<CheckIcon aria-hidden="true" />Save
		</Button>
	</form>
</Sheet>
