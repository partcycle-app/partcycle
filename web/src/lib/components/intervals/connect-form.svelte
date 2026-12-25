<!-- Links the account: at Intervals.icu (OAuth), or with an API key where the server takes one. -->
<script lang="ts">
	import { PlugsIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { linkError } from '#lib/intervals.js';
	import { settleDisconnect } from '#lib/sync.svelte.js';

	let {
		methods,
		onlinked
	}: {
		methods: components['schemas']['Method'][];
		/** Linked with an API key; OAuth comes back on its own page. */
		onlinked: () => Promise<void>;
	} = $props();

	const params = { path: { provider: 'intervals' as const } };
	const oauth = $derived(methods.includes('oauth'));

	let busy = $state<'oauth' | 'api_key' | null>(null);
	let apiKey = $state('');
	let error = $state<string | null>(null);

	async function connect(): Promise<void> {
		busy = 'oauth';
		error = null;
		try {
			await settleDisconnect();
			const result = await api.POST('/v1/integrations/{provider}/authorizations', { params });
			if (result.data !== undefined) {
				// Stays busy: the browser is leaving for Intervals.icu.
				location.assign(result.data.authorize_url);
				return;
			}
			error = linkError(problemOf(result), 'oauth');
		} catch {
			error = offline.detail ?? offline.title;
		}
		busy = null;
	}

	async function connectWithKey(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (busy !== null) {
			return;
		}
		busy = 'api_key';
		error = null;
		try {
			await settleDisconnect();
			const result = await api.PUT('/v1/integrations/{provider}', {
				params,
				body: { method: 'api_key', api_key: apiKey }
			});
			if (result.data === undefined) {
				error = linkError(problemOf(result), 'api_key');
				return;
			}
			apiKey = '';
			await onlinked();
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			busy = null;
		}
	}
</script>

<!-- Back from Intervals.icu with the browser's button: the page is as it was left. -->
<svelte:window
	onpageshow={(event: PageTransitionEvent) => {
		if (event.persisted) {
			busy = null;
		}
	}}
/>

<div class="flex flex-col gap-4">
	{#if oauth}
		<Button
			size="lg"
			onclick={() => void connect()}
			loading={busy === 'oauth'}
			disabled={busy === 'api_key'}
			class="sm:self-start desktop:h-dense desktop:text-small"
		>
			<PlugsIcon aria-hidden="true" />
			Connect Intervals.icu
		</Button>
	{/if}
	{#if methods.includes('api_key')}
		<form onsubmit={connectWithKey} class="flex max-w-md flex-col gap-2">
			<label for="api-key" class="font-medium">
				{oauth ? 'Or use your API key' : 'API key'}
			</label>
			<Input
				id="api-key"
				type="password"
				autocomplete="off"
				required
				bind:value={apiKey}
				aria-describedby="api-key-hint"
			/>
			<p id="api-key-hint" class="text-small text-muted-foreground">
				In Intervals.icu under Settings, Developer Settings. We store it encrypted.
			</p>
			<Button
				type="submit"
				size="lg"
				variant={oauth ? 'tonal' : 'default'}
				loading={busy === 'api_key'}
				disabled={busy === 'oauth'}
				class="mt-1 sm:self-start desktop:h-dense desktop:text-small"
			>
				Connect with key
			</Button>
		</form>
	{/if}
	{#if error !== null}
		<FormError message={error} />
	{/if}
</div>
