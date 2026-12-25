<!--
	Retire a part: it is worn out, sold or broken. It comes off where it hangs,
	keeps its distance and history, and the parts on it go to stock.
-->
<script lang="ts">
	import { ArchiveIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { SubtreeRow } from '#lib/bike.js';
	import type { Done } from '#lib/service.js';
	import ToStock from './to-stock.svelte';
	import WhenField from './when-field.svelte';

	let {
		subject,
		children,
		ondone
	}: {
		subject: { id: string; name: string; mount: object | null };
		children: SubtreeRow[];
		ondone: (done: Done) => void;
	} = $props();

	let when: string | null = $state(null);
	let saving = $state(false);
	let failure: string | null = $state(null);

	async function retireAt(at: string | null) {
		return api.PATCH('/v1/components/{id}', {
			params: { path: { id: subject.id } },
			body: { retired_at: at }
		});
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		saving = true;
		try {
			const result = await retireAt((when === null ? new Date() : new Date(when)).toISOString());
			if (result.data !== undefined) {
				// Undo cannot mount anything again, so it is only offered where nothing came off.
				const whole = subject.mount === null && children.length === 0;
				// Stays locked while the sheet closes and the page behind it loads.
				ondone({
					message: `${subject.name} retired`,
					undo: whole ? () => retireAt(null) : undefined
				});
				return;
			}
			const problem = problemOf(result);
			failure = problem.detail ?? problem.title;
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<ToStock parts={children} />
	<div class="segments"><WhenField bind:value={when} /></div>
	<p class="px-4 text-small text-muted-foreground">
		For parts that are worn out, sold or broken. {subject.name} keeps its distance and history but leaves
		your stock.
	</p>
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving}>
		<ArchiveIcon aria-hidden="true" />Retire
	</Button>
</form>
