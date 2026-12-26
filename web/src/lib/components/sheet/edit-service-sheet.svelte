<!--
	Corrects a service that was logged: when it was done, and its note. Its
	reminder counts from the new date. Opens from the history of a part and from
	the log of a bike, which also has the services on the bike itself.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import { refreshAll } from '$app/navigation';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { LoggedService } from '#lib/part.js';
	import { momentProblem, toLocalInput } from '#lib/service.js';
	import { showDone } from './done.js';
	import NoteField from './note-field.svelte';
	import Sheet from './sheet.svelte';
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
	const before = { when: toLocalInput(logged.at), note: logged.note };
	let when = $state<string | null>(before.when);
	let note = $state(before.note);
	let saving = $state(false);
	let failure = $state<string | null>(null);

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
				...(note === before.note ? {} : { notes: note.trim() === '' ? null : note.trim() })
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				saving = false;
				return;
			}
			const undo = {
				performed_at: logged.at.toISOString(),
				notes: logged.note === '' ? null : logged.note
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
