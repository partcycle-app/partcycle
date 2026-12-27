<!--
	Corrects a service that was logged: when it was done, its note, and the
	wax of a waxing. Its reminder counts from the new date. Opens from the history of a part and from
	the log of a bike, which also has the services on the bike itself.
-->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import { refreshAll } from '$app/navigation';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import { loadLubricants } from '#lib/shared/data.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { momentProblem, toLocalInput } from '#lib/shared/day.js';
	import { showDone } from './done.js';
	import NoteField from '#lib/components/ui/note-field.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import { noteText } from '#lib/service/service.js';
	import WaxField from './wax-field.svelte';
	import WhenField from '#lib/components/day/when-field.svelte';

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
	const saving = new Saving();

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
		await saving.submit(async () => {
			// Only what was changed: the field leaves out the seconds.
			const moved = when === before.when ? null : when;
			const wrong = moved === null ? null : momentProblem(moved, new Date());
			if (wrong !== null) {
				return wrong;
			}
			const answer = await ask(
				update({
					...(moved === null ? {} : { performed_at: new Date(moved).toISOString() }),
					...(note === before.note ? {} : { notes: noteText(note) }),
					...(wax === before.wax ? {} : { product_id: wax ?? null })
				})
			);
			if (!answer.ok) {
				return answer.message;
			}
			const undo = {
				performed_at: logged.at.toISOString(),
				notes: logged.note === '' ? null : logged.note,
				...(wax === before.wax ? {} : { product_id: logged.productId })
			};
			showDone({ message: 'Service saved', undo: () => update(undo) });
			await refreshAll();
			onclose();
			return null;
		});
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
		{#if saving.failure !== null}
			<FormError message={saving.failure} />
		{/if}
		<Button type="submit" size="lg" loading={saving.busy}>
			<CheckIcon aria-hidden="true" />Save
		</Button>
	</form>
</Sheet>
