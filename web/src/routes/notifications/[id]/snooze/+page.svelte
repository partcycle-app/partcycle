<!--
	"Remind me later" from the email: the sheet opens over the garage. Signed
	in, confirming lands on the garage with an undo toast. Without a session
	the link's token is enough to snooze; the page then says when the email
	comes again and offers sign-in.
-->
<script lang="ts">
	import { BellZIcon, PencilSimpleIcon } from 'phosphor-svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import Toaster from '#lib/components/app/toaster.svelte';
	import Chips from '#lib/components/sheet/chips.svelte';
	import Sheet from '#lib/components/sheet/sheet.svelte';
	import { StatusIcon } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { toLocalInput } from '#lib/service.js';
	import {
		chosenItems,
		formatWhen,
		itemsQuestion,
		maxAhead,
		minAhead,
		snoozeItems,
		snoozePresets,
		staysNote,
		validUntil
	} from '#lib/snooze.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const now = new Date();
	const notification = $derived(data.notification);
	const units = $derived(data.user?.unit_system ?? 'metric');
	const items = $derived(
		notification === null ? [] : snoozeItems(notification.content, units, now)
	);
	const presets = snoozePresets(now);

	/** Why the sheet can't snooze, if it can't. */
	const blocked = $derived.by(() => {
		if (notification === null) {
			return 'This link no longer works. Sign in to see what needs attention.';
		}
		if (!notification.snoozable) {
			return 'This message can’t be put off.';
		}
		if (notification.resurfaced_at !== null && notification.resurfaced_at !== undefined) {
			return 'This reminder came back already. The garage shows what is still due.';
		}
		return null;
	});

	let untouched = $state(true);
	let ticked = $state<string[]>([]);
	// Every item, or the ones snoozed before, until the rider changes them.
	const selected = $derived(
		untouched ? (notification?.snoozed_items ?? items.map((item) => item.id)) : ticked
	);

	function toggle(id: string, on: boolean): void {
		const next = selected.filter((other) => other !== id);
		ticked = on ? [...next, id] : next;
		untouched = false;
	}

	let preset = $state('tomorrow');
	let custom = $state(toLocalInput(new Date(presets[0].until)));
	const until = $derived(
		preset === 'custom'
			? new Date(custom)
			: (presets.find((p) => p.key === preset)?.until ?? presets[0].until)
	);
	const untilValid = $derived(!Number.isNaN(until.getTime()) && validUntil(until, now));

	let busy = $state(false);
	let problem = $state<string | null>(null);
	/** Snoozed without a session: when the email comes again. */
	let snoozedFor = $state<string | null>(null);

	async function close(): Promise<void> {
		await goto(resolve('/(app)'), { replace: true });
	}

	async function undo(): Promise<void> {
		const result = await api.DELETE('/v1/notifications/{id}/snooze', {
			params: { path: { id: data.id }, query: { token: data.token } }
		});
		if (result.response.ok) {
			snoozedFor = null;
		} else {
			showToast(problemOf(result).detail ?? 'Could not undo.');
		}
	}

	async function remind(): Promise<void> {
		if (busy || !untilValid || selected.length === 0) {
			return;
		}
		busy = true;
		problem = null;
		const result = await api
			.POST('/v1/notifications/{id}/snooze', {
				params: { path: { id: data.id } },
				body: {
					until: until.toISOString(),
					items: chosenItems(items, selected),
					token: data.token
				}
			})
			.catch(() => null);
		busy = false;
		if (result?.data === undefined) {
			problem = result === null ? offline.title : (problemOf(result).detail ?? 'Could not save.');
			return;
		}
		const when = formatWhen(until, new Date());
		showToast(`Reminding you ${when}`, { label: 'Undo', run: undo });
		if (data.user === null) {
			snoozedFor = when;
			return;
		}
		await close();
	}
</script>

<svelte:head>
	<title>Remind me later</title>
</svelte:head>

{#if snoozedFor !== null}
	<main class="mx-auto flex max-w-md flex-col gap-4 px-5 pt-11">
		<h1 class="text-heading font-heading tracking-tight">Reminding you {snoozedFor}</h1>
		<p class="text-muted-foreground">
			You’ll get the email again then, with what still needs attention.
		</p>
		<Button href={resolve('/sign-in')} class="w-fit">Sign in</Button>
	</main>
{:else}
	<!-- What the sheet opens over, for orientation. -->
	<div
		aria-hidden="true"
		class="mx-auto max-w-3xl px-5 pt-11 text-heading font-heading tracking-tight"
	>
		Garage
	</div>

	<Sheet title="Remind me later" label="Remind me later" onclose={close}>
		{#if blocked !== null || notification === null}
			<p>{blocked}</p>
			<Button href={resolve('/(app)')} variant="outline" class="w-fit">Open garage</Button>
		{:else}
			{#if items.length > 1}
				<fieldset class="flex flex-col gap-2">
					<legend class="mb-2 font-semibold">{itemsQuestion(notification.content)}</legend>
					<ul class="rounded-lg border bg-card">
						{#each items as item (item.id)}
							<li class="border-b last:border-b-0">
								<label
									class="flex min-h-12 cursor-pointer items-center gap-3 px-3 py-2 hover:bg-accent"
								>
									<input
										type="checkbox"
										checked={selected.includes(item.id)}
										onchange={(event) => {
											toggle(item.id, event.currentTarget.checked);
										}}
										class="size-5 flex-none accent-primary"
									/>
									<StatusIcon status="due" class="size-7" />
									<span class="min-w-0 flex-1 truncate font-semibold">{item.title}</span>
									<span class="font-mono text-small text-muted-foreground tabular-nums">
										{item.detail}
									</span>
								</label>
							</li>
						{/each}
					</ul>
				</fieldset>
			{:else}
				{#each items as item (item.id)}
					<div class="flex items-center gap-3 rounded-lg border bg-card px-3 py-2">
						<StatusIcon status="due" class="size-7" />
						<span class="min-w-0 flex-1 truncate font-semibold">{item.title}</span>
						<span class="font-mono text-small text-muted-foreground tabular-nums">
							{item.detail}
						</span>
					</div>
				{/each}
			{/if}

			<div class="flex flex-col gap-2">
				<p class="font-semibold">When?</p>
				<Chips
					label="When"
					bind:value={preset}
					options={[
						...presets.map((p) => ({ value: p.key, label: p.label })),
						{ value: 'custom', label: 'Custom', ariaLabel: 'Pick a time', icon: PencilSimpleIcon }
					]}
				/>
				{#if preset === 'custom'}
					<label for="until" class="sr-only">Remind me at</label>
					<input
						id="until"
						type="datetime-local"
						min={toLocalInput(new Date(now.getTime() + minAhead))}
						max={toLocalInput(new Date(now.getTime() + maxAhead))}
						bind:value={custom}
						class="min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono tabular-nums"
					/>
				{/if}
			</div>

			<p class="text-muted-foreground">
				{#if untilValid}
					<span class="font-mono tabular-nums">{formatWhen(until, now)}</span> · {staysNote(
						notification.content
					)}
				{:else}
					Pick a time between 15 minutes and 30 days from now.
				{/if}
			</p>
			{#if notification.snoozed_until !== null && notification.snoozed_until !== undefined}
				<p class="-mt-2 text-small text-muted-foreground">
					Already set for {formatWhen(new Date(notification.snoozed_until), now)}. Pick again to
					change it.
				</p>
			{/if}

			{#if problem !== null}
				<p role="alert" class="text-destructive">{problem}</p>
			{/if}

			<Button size="lg" disabled={busy || !untilValid || selected.length === 0} onclick={remind}>
				<BellZIcon size={20} aria-hidden="true" />Remind me
			</Button>
		{/if}
	</Sheet>
{/if}

<Toaster />
