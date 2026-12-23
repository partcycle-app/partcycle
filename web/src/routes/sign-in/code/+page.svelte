<script lang="ts">
	import { tick } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { REGEXP_ONLY_DIGITS } from 'bits-ui';
	import { ArrowClockwiseIcon, CaretLeftIcon, EnvelopeSimpleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import { webInbox } from '#lib/auth/mail.js';
	import {
		clearPendingLogin,
		readPendingLogin,
		savePendingLogin,
		type PendingLogin
	} from '#lib/auth/pending.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { delayed, Ring } from '#lib/components/loading/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as InputOTP from '#lib/components/ui/input-otp/index.js';

	const resendAfterSeconds = 30;

	let pending = $state<PendingLogin | null>(readPendingLogin(sessionStorage));
	let code = $state('');
	let checking = $state(false);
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
					: problem.title;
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
		if (pending === null) {
			return;
		}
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
			error =
				result.response.status === 429
					? 'Too many codes requested. The last one still works for 10 minutes, otherwise try again in an hour.'
					: problemOf(result).title;
		} catch {
			error = offline.detail ?? offline.title;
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
	<main class="mx-auto flex min-h-dvh max-w-md flex-col gap-5 px-6 pt-18 pb-8">
		<a
			href={resolve('/sign-in')}
			class="-ml-1 inline-flex min-h-11 items-center gap-0.5 self-start text-link"
		>
			<CaretLeftIcon size={18} aria-hidden="true" />Change email
		</a>
		<h1 class="mt-2 text-heading leading-tight font-heading tracking-tight">Check your email</h1>
		<p class="text-muted-foreground">
			We sent a 6-digit code to <b class="font-semibold text-foreground">{pending.email}</b>. It is
			valid for 10 minutes.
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
					Paste works too. We sign you in as soon as all six digits are in.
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
		<Button variant="ghost" disabled={resendIn > 0} onclick={() => void resend()}>
			<ArrowClockwiseIcon size={16} weight="bold" data-icon="inline-start" aria-hidden="true" />
			Resend code
			{#if resendIn > 0}
				<span class="font-mono text-muted-foreground tabular-nums">
					in {formatCountdown(resendIn)}
				</span>
			{/if}
		</Button>

		<p class="mt-auto text-center text-small text-muted-foreground">
			No email? Check spam, or the address above.
		</p>
	</main>
{/if}
