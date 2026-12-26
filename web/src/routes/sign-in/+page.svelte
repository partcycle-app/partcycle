<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { EnvelopeSimpleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { Problem } from '#lib/api/problem.js';
	import { readPendingLogin, savePendingLogin } from '#lib/auth/pending.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Label } from '#lib/components/ui/label/index.js';

	// "Change email" comes back here with the last address filled in.
	let email = $state(readPendingLogin(sessionStorage)?.email ?? '');
	let sending = $state(false);
	let error = $state<string | null>(null);

	async function sendCode(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		sending = true;
		error = null;
		try {
			const result = await api.POST('/v1/login-codes', { body: { email: email.trim() } });
			if (result.data !== undefined) {
				savePendingLogin(sessionStorage, {
					loginCodeId: result.data.id,
					email: email.trim(),
					expiresAt: result.data.expires_at,
					sentAt: Date.now()
				});
				await goto(resolve('/sign-in/code'));
				return;
			}
			error = messageFor(problemOf(result));
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			sending = false;
		}
	}

	function messageFor(problem: Problem): string {
		switch (problem.status) {
			case 403:
				return 'PartCycle is in a closed test. This address is not on the list yet.';
			case 422:
				return 'That doesn’t look like an email address.';
			case 429:
				return 'Too many codes requested. Try again in an hour.';
			default:
				return problem.detail ?? problem.title;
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
			aria-invalid={error === null ? undefined : true}
			aria-describedby={error === null ? undefined : 'email-error'}
		/>
	</div>
	{#if error !== null}
		<FormError id="email-error" message={error} />
	{/if}
	<Button type="submit" size="lg" loading={sending}>Send code</Button>
</form>

<p class="mt-auto text-center text-small text-muted-foreground lg:mt-6 lg:text-left">
	Open source. Host it yourself if you like.
</p>
