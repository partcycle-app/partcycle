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
	import FormError from '#lib/components/app/form-error.svelte';
	import { delayed, Ring } from '#lib/components/loading/index.js';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { readThemeChoice, setThemeChoice, type ThemeChoice } from '#lib/theme.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let theme = $state<ThemeChoice>(readThemeChoice(localStorage));
	$effect(() => {
		setThemeChoice(theme);
	});

	/** One session or all of them. */
	type Sessions = '/v1/sessions/current' | '/v1/sessions';
	let signingOut = $state<Sessions | null>(null);
	const leaving = delayed(() => signingOut !== null);
	let error = $state<string | null>(null);

	async function signOut(path: Sessions): Promise<void> {
		signingOut = path;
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
			signingOut = null;
		}
	}

	const sectionTitle = 'text-small font-medium text-muted-foreground';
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
		<div class="segments">
			<div class="flex items-center gap-3.5 px-4">
				<EnvelopeSimpleIcon size={24} class="flex-none" aria-hidden="true" />
				<span class="flex-none font-medium">Email address</span>
				<span class="ml-auto truncate text-small text-muted-foreground">{data.user.email}</span>
			</div>
			<button
				type="button"
				onclick={() => signOut('/v1/sessions/current')}
				disabled={signingOut !== null}
				aria-busy={signingOut === '/v1/sessions/current'}
				class="flex w-full items-center gap-3.5 px-4 text-left hover:bg-raised"
			>
				{#if leaving.current && signingOut === '/v1/sessions/current'}
					<Ring class="mx-0.5" />
				{:else}
					<SignOutIcon size={24} aria-hidden="true" />
				{/if}
				<span class="font-medium">Sign out</span>
			</button>
			<button
				type="button"
				onclick={() => signOut('/v1/sessions')}
				disabled={signingOut !== null}
				aria-busy={signingOut === '/v1/sessions'}
				class="flex w-full items-center gap-3.5 px-4 text-left hover:bg-raised"
			>
				{#if leaving.current && signingOut === '/v1/sessions'}
					<Ring class="mx-0.5" />
				{:else}
					<DevicesIcon size={24} aria-hidden="true" />
				{/if}
				<span class="font-medium">Sign out on all devices</span>
			</button>
		</div>
		{#if error !== null}
			<FormError message={error} />
		{/if}
	</section>
</main>
