<!--
	Deletes a part, a bike or the account for good. The API cannot bring it back and other
	numbers change with it, so this says what is lost instead of offering Undo.
	Something that was ridden is better retired; that is then the main action.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { ArchiveIcon, TrashIcon } from 'phosphor-svelte';
	import { offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let {
		what,
		remove,
		ondone,
		retire = null,
		check,
		confirm,
		children
	}: {
		/** "part", "bike", "account" */
		what: string;
		remove: () => Promise<Parameters<typeof problemOf>[0]>;
		/** It is gone. Stays locked until the screen has moved on. */
		ondone: () => void;
		/** The way to retire it instead, if it was ridden and is still in use. */
		retire?: { href?: string; onclick?: (event: MouseEvent) => void } | null;
		/** Says what is missing before it may be deleted; `null`: nothing. */
		check?: () => string | null;
		/** Fields for that, above the button. */
		confirm?: Snippet;
		/** What is lost, as list items. */
		children: Snippet;
	} = $props();

	let saving = $state(false);
	let failure: string | null = $state(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = check?.() ?? null;
		if (failure !== null) {
			return;
		}
		saving = true;
		try {
			const result = await remove();
			// Gone already, e.g. deleted on another device: just as good.
			if (result.response.ok || result.response.status === 404) {
				ondone();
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
	<ul class="flex list-disc flex-col gap-2 pr-4 pl-8 marker:text-muted-foreground">
		{@render children()}
		<li>This cannot be undone.</li>
	</ul>
	{#if retire !== null}
		<p class="px-4 text-small text-muted-foreground">
			Sold, worn out or broken? Retire it instead: it leaves your lists but keeps its history.
		</p>
	{/if}
	{@render confirm?.()}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<div class="flex flex-col gap-1">
		{#if retire !== null}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- resolve()d by the caller -->
			<Button size="lg" href={retire.href} onclick={retire.onclick} data-sveltekit-replacestate>
				<ArchiveIcon aria-hidden="true" />Retire instead
			</Button>
		{/if}
		<Button
			type="submit"
			size="lg"
			variant={retire === null ? 'default' : 'ghost'}
			loading={saving}
		>
			<TrashIcon aria-hidden="true" />Delete {what}
		</Button>
	</div>
</form>
