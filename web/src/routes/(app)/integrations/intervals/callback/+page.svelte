<!--
  Where Intervals.icu sends the user back to (INTERVALS_REDIRECT_URI). Its
  address is registered there, so it must not change.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { Ring } from '#lib/components/loading/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { linkError } from '#lib/intervals.js';

	let error = $state<string | null>(null);

	async function finish(): Promise<void> {
		const code = page.url.searchParams.get('code');
		const state = page.url.searchParams.get('state');
		if (code === null || state === null) {
			error = 'Nothing was connected: Intervals.icu did not give access.';
			return;
		}
		try {
			const result = await api.PUT('/v1/integrations/{provider}', {
				params: { path: { provider: 'intervals' } },
				body: { method: 'oauth', code, state }
			});
			if (result.data === undefined) {
				error = linkError(problemOf(result), 'oauth');
				return;
			}
		} catch {
			error = offline.detail ?? offline.title;
			return;
		}
		await goto(resolve('/(app)/more/intervals'), { replace: true });
		await refreshAll();
	}

	onMount(() => {
		void finish();
	});
</script>

<svelte:head>
	<title>Intervals.icu</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4.5 px-4 pt-7 pb-6 xl:mx-0 xl:px-7 xl:pt-5">
	<PageHeader title="Intervals.icu" />
	{#if error === null}
		<p role="status" class="flex items-center gap-3 px-1 text-muted-foreground">
			<Ring />Connecting your account
		</p>
	{:else}
		<FormError message={error} />
		<Button href={resolve('/(app)/more/intervals')} class="self-start">Try again</Button>
	{/if}
</main>
