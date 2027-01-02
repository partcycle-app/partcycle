<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { EnvelopeSimpleIcon } from 'phosphor-svelte';
	import { ask, type Refused } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { readPendingLogin, savePendingLogin } from '#lib/auth/pending.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import { privacyUrl, termsUrl } from '#lib/shared/legal.js';
	import { Saving } from '#lib/shared/saving.svelte.js';

	// "Change email" comes back here with the last address filled in.
	let email = $state(readPendingLogin(sessionStorage)?.email ?? '');
	const sending = new Saving();

	async function sendCode(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await sending.run(async () => {
			const address = email.trim();
			const answer = await ask(api.POST('/v1/login-codes', { body: { email: address } }));
			if (!answer.ok) {
				return messageFor(answer);
			}
			savePendingLogin(sessionStorage, {
				loginCodeId: answer.data.id,
				email: address,
				expiresAt: answer.data.expires_at,
				sentAt: Date.now()
			});
			await goto(resolve('/sign-in/code'));
			return null;
		});
	}

	function messageFor({ problem, message }: Refused): string {
		switch (problem.status) {
			case 403:
				return 'PartCycle is in a closed test. This address is not on the list yet.';
			case 422:
				return 'That doesn’t look like an email address.';
			case 429:
				return 'Too many codes requested. Try again in an hour.';
			default:
				return message;
		}
	}
</script>

<svelte:head>
	<title>Sign in</title>
</svelte:head>

{#if page.state.accountDeleted === true}
	<p role="status" class="rounded-xl bg-raised px-4 py-3">Your account is deleted.</p>
{/if}

<div>
	<h1 class="sr-only text-title font-semibold lg:not-sr-only">Sign in</h1>
	<p class="text-muted-foreground">Sign in with a code. No password.</p>
</div>

<form class="flex flex-col gap-3" onsubmit={sendCode} novalidate>
	<Label for="email">Email</Label>
	<div class="relative">
		<EnvelopeSimpleIcon
			size={20}
			aria-hidden="true"
			class="pointer-events-none absolute top-1/2 left-4 -translate-y-1/2"
		/>
		<Input
			id="email"
			type="email"
			autocomplete="email"
			inputmode="email"
			required
			placeholder="you@example.com"
			class="pl-12"
			bind:value={email}
			aria-invalid={sending.failure === null ? undefined : true}
			aria-describedby={sending.failure === null ? undefined : 'email-error'}
		/>
	</div>
	{#if sending.failure !== null}
		<FormError id="email-error" message={sending.failure} />
	{/if}
	<Button type="submit" size="lg" loading={sending.busy}>Send code</Button>
	{#if termsUrl !== '' || privacyUrl !== ''}
		<p class="text-small text-muted-foreground">
			{#if termsUrl !== ''}
				By signing in you accept the {@render legal(termsUrl, 'terms of service')}.
			{/if}
			{#if privacyUrl !== ''}
				How we handle your data is in the {@render legal(privacyUrl, 'privacy policy')}.
			{/if}
		</p>
	{/if}
</form>

<p class="mt-auto text-center text-small text-muted-foreground lg:mt-6 lg:text-left">
	Open source. Host it yourself if you like.
</p>

{#snippet legal(href: string, text: string)}
	<a {href} rel="external noopener noreferrer" target="_blank" class="underline underline-offset-2">
		{text}
	</a>
{/snippet}
