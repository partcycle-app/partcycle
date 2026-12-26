<script lang="ts">
	import { tick } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { REGEXP_ONLY_DIGITS } from 'bits-ui';
	import { EnvelopeSimpleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import { webInbox } from '#lib/auth/mail.js';
	import {
		clearPendingLogin,
		readPendingLogin,
		savePendingLogin,
		type PendingLogin
	} from '#lib/auth/pending.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { delayed, Ring } from '#lib/components/loading/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as InputOTP from '#lib/components/ui/input-otp/index.js';

	const resendAfterSeconds = 30;

	let pending = $state<PendingLogin | null>(readPendingLogin(sessionStorage));
	let code = $state('');
	let checking = $state(false);
	let sending = $state(false);
	const signingIn = delayed(() => checking);
	let error = $state<string | null>(null);
	let now = $state(Date.now());
	let codeInput = $state<HTMLInputElement | null>(null);

	const inbox = $derived(pending === null ? null : webInbox(pending.email));
	const resendIn = $derived(
		pending === null
			? 0
			: Math.max(0, Math.ceil((pending.sentAt + resendAfterSeconds * 1000 - now) / 1000))
	);

	$effect(() => {
		if (pending === null) {
			void goto(resolve('/sign-in'), { replace: true });
		}
	});

	// The code is the only thing to do here, so the field starts focused.
	$effect(() => {
		codeInput?.focus();
	});

	$effect(() => {
		const timer = setInterval(() => (now = Date.now()), 1000);
		return () => {
			clearInterval(timer);
		};
	});

	async function signIn(value: string): Promise<void> {
		if (pending === null || checking) {
			return;
		}
		checking = true;
		error = null;
		try {
			const result = await api.POST('/v1/sessions', {
				body: { login_code_id: pending.loginCodeId, code: value, token_in: 'cookie' }
			});
			if (result.data !== undefined) {
				clearPendingLogin(sessionStorage);
				await refreshAll();
				await goto(resolve('/(app)'), { replace: true });
				return;
			}
			const problem = problemOf(result);
			error =
				result.response.status === 401
					? problem.code === 'code_expired'
						? 'This code has expired. Send a new one.'
						: 'That code doesn’t match. Check the email and try again.'
					: (problem.detail ?? problem.title);
			code = '';
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			checking = false;
		}
		// The field was disabled while checking; put the cursor back for the retry.
		await tick();
		codeInput?.focus();
	}

	async function resend(): Promise<void> {
		if (pending === null || sending) {
			return;
		}
		sending = true;
		error = null;
		try {
			const result = await api.POST('/v1/login-codes', { body: { email: pending.email } });
			if (result.data !== undefined) {
				pending = {
					loginCodeId: result.data.id,
					email: pending.email,
					expiresAt: result.data.expires_at,
					sentAt: Date.now()
				};
				savePendingLogin(sessionStorage, pending);
				code = '';
				return;
			}
			const problem = problemOf(result);
			error =
				result.response.status === 429
					? 'Too many codes requested. The last one still works for 10 minutes, otherwise try again in an hour.'
					: (problem.detail ?? problem.title);
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			sending = false;
		}
	}

	function formatCountdown(seconds: number): string {
		return `${String(Math.floor(seconds / 60))}:${String(seconds % 60).padStart(2, '0')}`;
	}
</script>

<svelte:head>
	<title>Check your email</title>
</svelte:head>

{#if pending !== null}
	<div class="pt-5 lg:pt-0">
		<PageHeader
			title="Check your email"
			back={{ href: resolve('/sign-in'), label: 'the email address' }}
		/>
	</div>
	<p class="text-muted-foreground">
		We sent a 6-digit code to <b class="font-semibold wrap-anywhere text-foreground">
			{pending.email}
		</b>. It is valid for 10 minutes.
	</p>

	<div class="flex flex-col gap-2">
		<InputOTP.Root
			maxlength={6}
			pattern={REGEXP_ONLY_DIGITS}
			inputmode="numeric"
			autocomplete="one-time-code"
			aria-label="6-digit code"
			aria-invalid={error === null ? undefined : true}
			disabled={checking}
			bind:value={code}
			bind:inputRef={codeInput}
			onComplete={(value: string) => void signIn(value)}
		>
			{#snippet children({ cells })}
				<InputOTP.Group class="w-full justify-between">
					{#each cells as cell, index (index)}
						<InputOTP.Slot {cell} />
					{/each}
				</InputOTP.Group>
			{/snippet}
		</InputOTP.Root>
		{#if signingIn.current}
			<p role="status" class="flex items-center gap-2 text-small">
				<Ring class="size-4" />Signing in
			</p>
		{:else if error === null}
			<p class="text-small text-muted-foreground">
				Pasting works too. You are signed in as soon as the code is complete.
			</p>
		{:else}
			<FormError message={error} />
		{/if}
	</div>

	{#if inbox !== null}
		<Button href={inbox} target="_blank" rel="noopener noreferrer" size="lg">
			<EnvelopeSimpleIcon data-icon="inline-start" aria-hidden="true" />Open inbox
		</Button>
	{/if}
	<Button variant="ghost" disabled={resendIn > 0} loading={sending} onclick={() => void resend()}>
		{resendIn > 0 ? `Send again in ${formatCountdown(resendIn)}` : 'Send again'}
	</Button>

	<p class="mt-auto text-center text-small text-muted-foreground lg:mt-0">
		No email? Check spam, or the address above.
	</p>
{/if}
