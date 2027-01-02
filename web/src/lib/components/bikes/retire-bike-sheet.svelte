<!--
	Retire a bike: it was sold, stolen or broken. It keeps its rides and leaves
	the garage; its parts go with it or to stock.
-->
<script lang="ts">
	import { ArchiveIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import WhenField from '#lib/components/day/when-field.svelte';

	let {
		bike,
		ondone,
		onclose
	}: {
		bike: components['schemas']['BikeDetail'];
		ondone: (done: Done) => Promise<void>;
		onclose: () => void;
	} = $props();

	let parts: components['schemas']['PartsGoTo'] = $state('retired');
	let when: string | null = $state(null);
	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			const path = { id: bike.id };
			const at = (when === null ? new Date() : new Date(when)).toISOString();
			const answer = await ask(
				api.POST('/v1/bikes/{id}/retire', { params: { path }, body: { at, parts } }),
				{ invalid_interval: 'A part was mounted after that date. Pick a later one.' }
			);
			if (!answer.ok) {
				return answer.message;
			}
			await ondone({
				message: `${bike.name} retired`,
				undo: () => api.POST('/v1/bikes/{id}/restore', { params: { path } })
			});
			return null;
		});
	}
</script>

<Sheet
	submits="Retire"
	title="Retire bike"
	subtitle={bike.name}
	label={`Retire ${bike.name}`}
	{onclose}
>
	<form onsubmit={save} class="flex flex-col gap-5" novalidate>
		{#if bike.components.length > 0}
			<div class="flex flex-col gap-2">
				<p class="px-4 text-small font-medium text-muted-foreground">Its parts</p>
				<Segmented
					label="Its parts"
					options={[
						{ value: 'retired', label: 'Go with it' },
						{ value: 'stock', label: 'Go to stock' }
					]}
					bind:value={parts}
				/>
				<p class="px-4 text-small text-muted-foreground">
					{parts === 'retired'
						? 'For a bike that is sold or gone as it is. Its parts are retired with it.'
						: 'For a bike you take apart. Its parts can go on another one.'}
				</p>
			</div>
		{/if}
		<div class="segments"><WhenField bind:value={when} /></div>
		<p class="px-4 text-small text-muted-foreground">
			{bike.name} keeps its rides and history. You find it at the end of the garage and can bring it back.
		</p>
		{#if saving.failure !== null}
			<FormError message={saving.failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving.busy}>
			<ArchiveIcon aria-hidden="true" />Retire
		</Button>
	</form>
</Sheet>
