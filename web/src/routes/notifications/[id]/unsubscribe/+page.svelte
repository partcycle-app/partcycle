<!--
	"Unsubscribe" from an email: asks first, because mail scanners open links
	too, then turns off that kind of email. The link's token is enough.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const topics: Record<components['schemas']['NotificationKind'], string> = {
		service_due: 'due services',
		part_worn: 'worn parts',
		activity_conflicts: 'overlapping rides',
		import_finished: 'finished imports'
	};

	let unsubscribed = $state(false);
	const saving = new Saving();

	/** Turns the emails off, or on again. */
	async function change(off: boolean): Promise<void> {
		await saving.run(async () => {
			const link = { params: { path: { id: data.id }, query: { token: data.token } } };
			const path = '/v1/notifications/{id}/unsubscribe';
			const answer = await ask(off ? api.POST(path, link) : api.DELETE(path, link));
			if (!answer.ok) {
				return answer.message;
			}
			unsubscribed = off;
			return null;
		});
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
		{#if saving.failure !== null}
			<FormError message={saving.failure} />
		{/if}
		{#if unsubscribed}
			<Button
				variant="tonal"
				size="lg"
				class="mt-2"
				loading={saving.busy}
				onclick={() => change(false)}
			>
				Undo
			</Button>
		{:else}
			<Button size="lg" class="mt-2" loading={saving.busy} onclick={() => change(true)}>
				Unsubscribe
			</Button>
		{/if}
	{/if}
</main>
