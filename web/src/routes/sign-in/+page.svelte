<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ArrowRightIcon, BicycleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import { readPendingLogin, savePendingLogin } from '#lib/auth/pending.js';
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
			error = messageFor(result.response.status, problemOf(result).title);
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			sending = false;
		}
	}

	function messageFor(status: number, title: string): string {
		switch (status) {
			case 422:
				return 'That doesn’t look like an email address.';
			case 429:
				return 'Too many codes for this address. Try again in an hour.';
			default:
				return title;
		}
	}
</script>

<svelte:head>
	<title>Sign in</title>
</svelte:head>

<main class="mx-auto flex min-h-dvh max-w-md flex-col gap-5 px-6 pt-30 pb-8">
	<div
		class="flex size-14 items-center justify-center rounded-xl border bg-background text-muted-foreground"
	>
		<BicycleIcon size={36} aria-hidden="true" />
	</div>
	<h1 class="text-heading leading-tight font-heading tracking-tight">
		Track every part.<br />Know when it’s done.
	</h1>
	<p class="text-muted-foreground">Sign in with a code. No password.</p>

	<form class="flex flex-col gap-5" onsubmit={sendCode} novalidate>
		<div class="flex flex-col gap-2">
			<Label for="email">Email</Label>
			<Input
				id="email"
				type="email"
				autocomplete="email"
				inputmode="email"
				required
				bind:value={email}
				aria-invalid={error === null ? undefined : true}
				aria-describedby={error === null ? undefined : 'email-error'}
				class="h-13 text-lead"
			/>
			{#if error !== null}
				<p id="email-error" class="text-small text-status-soon" role="alert">{error}</p>
			{/if}
		</div>
		<Button type="submit" size="lg" class="h-13" disabled={sending}>
			Send code<ArrowRightIcon data-icon="inline-end" aria-hidden="true" />
		</Button>
	</form>

	<p class="mt-auto text-center text-small text-muted-foreground">
		Open source · self-hostable · your data, exportable
	</p>
</main>
