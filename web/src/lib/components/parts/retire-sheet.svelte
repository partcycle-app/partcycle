<!--
	Retire a part: it is worn out, sold or broken. It comes off where it hangs,
	keeps its distance and history, and the parts on it go to stock.
-->
<script lang="ts">
	import { ArchiveIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import ToStock from './to-stock.svelte';
	import WhenField from '#lib/components/day/when-field.svelte';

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
	const saving = new Saving();

	async function retireAt(at: string | null) {
		return api.PATCH('/v1/components/{id}', {
			params: { path: { id: subject.id } },
			body: { retired_at: at }
		});
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			const at = when === null ? new Date() : new Date(when);
			const answer = await ask(retireAt(at.toISOString()));
			if (!answer.ok) {
				return answer.message;
			}
			// Undo cannot mount anything again, so it is only offered where nothing came off.
			const whole = subject.mount === null && children.length === 0;
			ondone({
				message: `${subject.name} retired`,
				undo: whole ? () => retireAt(null) : undefined
			});
			return null;
		});
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<ToStock parts={children} />
	<div class="segments"><WhenField bind:value={when} /></div>
	<p class="px-4 text-small text-muted-foreground">
		For parts that are worn out, sold or broken. {subject.name} keeps its distance and history but leaves
		your stock.
	</p>
	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving.busy}>
		<ArchiveIcon aria-hidden="true" />Retire
	</Button>
</form>
