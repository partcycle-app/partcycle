<!--
	Retire a bike: it was sold, stolen or broken. It keeps its rides and leaves
	the garage; its parts go with it or to stock.
-->
<script lang="ts">
	import { ArchiveIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { Done } from '#lib/service.js';
	import Segmented from './segmented.svelte';
	import Sheet from './sheet.svelte';
	import WhenField from './when-field.svelte';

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
	let saving = $state(false);
	let failure: string | null = $state(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		saving = true;
		const path = { id: bike.id };
		try {
			const result = await api.POST('/v1/bikes/{id}/retire', {
				params: { path },
				body: { at: (when === null ? new Date() : new Date(when)).toISOString(), parts }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure =
					problem.code === 'invalid_interval'
						? 'A part was mounted after that date. Pick a later one.'
						: (problem.detail ?? problem.title);
				return;
			}
			await ondone({
				message: `${bike.name} retired`,
				undo: () => api.POST('/v1/bikes/{id}/restore', { params: { path } })
			});
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}
</script>

<Sheet title="Retire bike" subtitle={bike.name} label={`Retire ${bike.name}`} {onclose}>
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
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving}>
			<ArchiveIcon aria-hidden="true" />Retire
		</Button>
	</form>
</Sheet>
