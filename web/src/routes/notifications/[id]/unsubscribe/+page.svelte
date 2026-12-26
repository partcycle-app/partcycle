<!--
	"Unsubscribe" from an email: asks first, because mail scanners open links
	too, then turns off that kind of email. The link's token is enough.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const topics: Record<components['schemas']['NotificationKind'], string> = {
		service_due: 'due services',
		part_worn: 'worn parts',
		activity_conflicts: 'overlapping rides',
		import_finished: 'finished imports'
	};

	let unsubscribed = $state(false);
	let busy = $state(false);
	let problem = $state<string | null>(null);

	/** Turns the emails off, or on again. */
	async function change(off: boolean): Promise<void> {
		if (busy) {
			return;
		}
		busy = true;
		problem = null;
		const link = { params: { path: { id: data.id }, query: { token: data.token } } };
		const path = '/v1/notifications/{id}/unsubscribe';
		const result = await (off ? api.POST(path, link) : api.DELETE(path, link)).catch(() => null);
		busy = false;
		if (result?.response.ok === true) {
			unsubscribed = off;
		} else {
			problem = result === null ? offline.title : (problemOf(result).detail ?? 'Could not save.');
		}
	}
</script>

<svelte:head>
	<title>Unsubscribe</title>
</svelte:head>

<main class="mx-auto flex max-w-md flex-col gap-3 px-4 pt-7">
	{#if data.kind === null}
		<h1 class="pt-3 text-heading leading-tight font-semibold tracking-tight">
			This link no longer works
		</h1>
		<p class="text-muted-foreground">
			Sign in to choose which emails you get, under Notifications in the settings.
		</p>
		<Button href={resolve('/(app)/more')} size="lg" class="mt-2">Open settings</Button>
	{:else}
		<h1 class="pt-3 text-heading leading-tight font-semibold tracking-tight">
			{unsubscribed ? 'You’re unsubscribed' : `Stop emails about ${topics[data.kind]}?`}
		</h1>
		<p class="text-muted-foreground">
			{#if unsubscribed}
				No more emails about {topics[data.kind]}. You can turn them on again in the settings.
			{:else}
				All other emails stay as they are.
			{/if}
		</p>
		{#if problem !== null}
			<FormError message={problem} />
		{/if}
		{#if unsubscribed}
			<Button variant="tonal" size="lg" class="mt-2" loading={busy} onclick={() => change(false)}>
				Undo
			</Button>
		{:else}
			<Button size="lg" class="mt-2" loading={busy} onclick={() => change(true)}>
				Unsubscribe
			</Button>
		{/if}
	{/if}
</main>
