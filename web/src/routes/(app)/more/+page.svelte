<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		DevicesIcon,
		EnvelopeSimpleIcon,
		MonitorIcon,
		MoonIcon,
		SignOutIcon,
		SunIcon
	} from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { readThemeChoice, setThemeChoice, type ThemeChoice } from '#lib/theme.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let theme = $state<ThemeChoice>(readThemeChoice(localStorage));
	$effect(() => {
		setThemeChoice(theme);
	});

	let signingOut = $state(false);
	let error = $state<string | null>(null);

	async function signOut(path: '/v1/sessions/current' | '/v1/sessions'): Promise<void> {
		signingOut = true;
		error = null;
		try {
			const result = await api.DELETE(path);
			// 401: the session was already gone, which is what we wanted.
			if (result.response.ok || result.response.status === 401) {
				await goto(resolve('/sign-in'), { replace: true });
				return;
			}
			const problem = problemOf(result);
			error = problem.detail ?? problem.title;
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			signingOut = false;
		}
	}

	const sectionTitle =
		'font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase';
</script>

<svelte:head>
	<title>Settings</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-3 px-5 pt-11 pb-6">
	<h1 class="mb-3 text-heading font-heading tracking-tight">Settings</h1>

	<section class="flex flex-col gap-2" aria-labelledby="appearance">
		<h2 id="appearance" class={sectionTitle}>Appearance</h2>
		<Segmented
			label="Theme"
			bind:value={theme}
			options={[
				{ value: 'system', label: 'System', icon: MonitorIcon },
				{ value: 'dark', label: 'Dark', icon: MoonIcon },
				{ value: 'light', label: 'Light', icon: SunIcon }
			]}
		/>
		<p class="text-small text-muted-foreground">Only on this device.</p>
	</section>

	<section class="mt-4 flex flex-col gap-2" aria-labelledby="account">
		<h2 id="account" class={sectionTitle}>Account</h2>
		<div class="rounded-lg border bg-card">
			<div class="flex min-h-12 items-center gap-3 border-b px-3">
				<EnvelopeSimpleIcon size={20} class="text-muted-foreground" aria-hidden="true" />
				<span class="font-semibold">Email address</span>
				<span class="ml-auto truncate text-small text-muted-foreground">{data.user.email}</span>
			</div>
			<button
				type="button"
				onclick={() => signOut('/v1/sessions/current')}
				disabled={signingOut}
				class="flex min-h-12 w-full items-center gap-3 border-b px-3 text-left hover:bg-accent disabled:opacity-60"
			>
				<SignOutIcon size={20} class="text-muted-foreground" aria-hidden="true" />
				<span class="font-semibold">Sign out</span>
			</button>
			<button
				type="button"
				onclick={() => signOut('/v1/sessions')}
				disabled={signingOut}
				class="flex min-h-12 w-full items-center gap-3 px-3 text-left hover:bg-accent disabled:opacity-60"
			>
				<DevicesIcon size={20} class="text-muted-foreground" aria-hidden="true" />
				<span class="font-semibold">Sign out on all devices</span>
			</button>
		</div>
		{#if error !== null}
			<p role="alert" class="text-small text-destructive">{error}</p>
		{/if}
	</section>
</main>
