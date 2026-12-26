<!--
	Corrects a service that was logged: when it was done, its note, and the
	wax of a waxing. Its reminder counts from the new date. Opens from the history of a part and from
	the log of a bike, which also has the services on the bike itself.
-->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import { refreshAll } from '$app/navigation';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { LoggedService } from '#lib/part.js';
	import { loadLubricants } from '#lib/products.js';
	import { momentProblem, toLocalInput } from '#lib/service.js';
	import { showDone } from './done.js';
	import NoteField from './note-field.svelte';
	import Sheet from './sheet.svelte';
	import WaxField from './wax-field.svelte';
	import WhenField from './when-field.svelte';

	let {
		service,
		partName,
		onclose
	}: {
		service: LoggedService;
		partName: string;
		/** Also after saving, once the page shows the change. */
		onclose: () => void;
	} = $props();

	// As it was when the form opened: Undo still needs it after the form is gone.
	const logged = untrack(() => service);
	const before = {
		when: toLocalInput(logged.at),
		note: logged.note,
		wax: logged.productId ?? undefined
	};
	let when = $state<string | null>(before.when);
	let note = $state(before.note);
	let wax = $state(before.wax);
	let catalog = $state<components['schemas']['CatalogItem'][] | null>(null);
	/** Without the catalog the rest can still be corrected. */
	let noCatalog = $state(false);
	let saving = $state(false);
	let failure = $state<string | null>(null);

	onMount(async () => {
		if (logged.kind === 'wax') {
			try {
				catalog = await loadLubricants(fetch);
			} catch {
				noCatalog = true;
			}
		}
	});

	function update(body: components['schemas']['UpdateService']) {
		return api.PATCH('/v1/services/{id}', { params: { path: { id: logged.id } }, body });
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		// Only what was changed: the field leaves out the seconds.
		const moved = when === before.when ? null : when;
		failure = moved === null ? null : momentProblem(moved, new Date());
		if (failure !== null) {
			return;
		}
		saving = true;
		try {
			const result = await update({
				...(moved === null ? {} : { performed_at: new Date(moved).toISOString() }),
				...(note === before.note ? {} : { notes: note.trim() === '' ? null : note.trim() }),
				...(wax === before.wax ? {} : { product_id: wax ?? null })
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				saving = false;
				return;
			}
			const undo = {
				performed_at: logged.at.toISOString(),
				notes: logged.note === '' ? null : logged.note,
				...(wax === before.wax ? {} : { product_id: logged.productId })
			};
			showDone({ message: 'Service saved', undo: () => update(undo) });
			await refreshAll();
			onclose();
		} catch {
			failure = offline.detail ?? offline.title;
			saving = false;
		}
	}
</script>

<Sheet
	title="Edit service"
	subtitle={`${logged.text}, ${partName}`}
	label={`Edit service of ${partName}`}
	{onclose}
>
	<form onsubmit={save} class="flex flex-col gap-5" novalidate>
		{#if noCatalog}
			<p class="px-4 text-small text-muted-foreground">
				The waxes could not be loaded. The wax stays as it is.
			</p>
		{:else if logged.kind === 'wax'}
			<WaxField {catalog} usual={before.wax} bind:value={wax} />
		{/if}
		<div class="segments">
			<WhenField bind:value={when} />
			<NoteField bind:value={note} />
		</div>
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving}>
			<CheckIcon aria-hidden="true" />Save
		</Button>
	</form>
</Sheet>
