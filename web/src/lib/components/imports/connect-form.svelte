<!-- Links the account: at Intervals.icu (OAuth), or with an API key where the server takes one. -->
<script lang="ts">
	import { PlugsIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { linkError } from '#lib/imports/intervals.js';
	import { settleDisconnect } from '#lib/imports/sync.svelte.js';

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
		await settleDisconnect();
		const answer = await ask(api.POST('/v1/integrations/{provider}/authorizations', { params }));
		if (answer.ok) {
			// Stays busy: the browser is leaving for Intervals.icu.
			location.assign(answer.data.authorize_url);
			return;
		}
		error = linkError(answer.problem, 'oauth');
		busy = null;
	}

	async function connectWithKey(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (busy !== null) {
			return;
		}
		busy = 'api_key';
		error = null;
		await settleDisconnect();
		const answer = await ask(
			api.PUT('/v1/integrations/{provider}', {
				params,
				body: { method: 'api_key', api_key: apiKey }
			})
		);
		if (answer.ok) {
			apiKey = '';
			await onlinked();
		} else {
			error = linkError(answer.problem, 'api_key');
		}
		busy = null;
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
