<!-- All settings, in two columns where there is room. -->
<script lang="ts">
	import { version } from '$app/env';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		BookOpenIcon,
		CaretRightIcon,
		ChatTextIcon,
		CodeIcon,
		DevicesIcon,
		DeviceMobileIcon,
		EnvelopeSimpleIcon,
		FileTextIcon,
		PathIcon,
		MonitorIcon,
		MoonIcon,
		ShieldCheckIcon,
		SignOutIcon,
		SunIcon,
		TrashIcon,
		UploadSimpleIcon,
		WarningIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import { ask, type Result } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { DeleteAccountSheet, ExportRow } from '#lib/components/account/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import { IntervalsRow } from '#lib/components/imports/index.js';
	import { delayed, Ring } from '#lib/components/loading/index.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import Switch from '#lib/components/ui/switch.svelte';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { privacyUrl, termsUrl } from '#lib/shared/legal.js';
	import { settleToasts } from '#lib/shared/toast.svelte.js';
	import { readThemeChoice, setThemeChoice, type ThemeChoice } from '#lib/shared/theme.js';
	import { movePane } from '#lib/shared/transition.js';

	type Channel = keyof components['schemas']['Channels'];
	type Kind = keyof components['schemas']['Kinds'];

	let {
		data
	}: {
		data: {
			user: components['schemas']['User'];
			intervals: components['schemas']['Integration'] | null;
			notifications: components['schemas']['NotificationSettings'];
		};
	} = $props();

	// ---- Notifications and units: saved with every change ----

	/** Shows a change at once; the loaded settings again if it fails. */
	let notifications = $derived(data.notifications);
	let units = $derived(data.user.unit_system);
	let saveError = $state<string | null>(null);

	const kinds: { kind: Kind; label: string; icon: typeof WrenchIcon }[] = [
		{ kind: 'service_due', label: 'Service due', icon: WrenchIcon },
		{ kind: 'part_worn', label: 'Part worn', icon: WarningIcon },
		{ kind: 'activity_conflicts', label: 'Same ride twice', icon: PathIcon },
		{ kind: 'import_finished', label: 'Import finished', icon: UploadSimpleIcon }
	];

	/** Each channel with the kinds that go out on it. A new channel is a new entry here. */
	const channels = $derived<
		{ channel: Channel; label: string; note: string; icon: typeof WrenchIcon }[]
	>([{ channel: 'email', label: 'Email', note: data.user.email, icon: EnvelopeSimpleIcon }]);

	/** Runs a save and says why it failed, if it did. */
	async function save(request: Promise<Result>): Promise<boolean> {
		saveError = null;
		const answer = await ask(request);
		if (!answer.ok) {
			saveError = answer.message;
		}
		return answer.ok;
	}

	async function notify(
		change: components['schemas']['UpdateNotificationSettings'],
		shown: typeof notifications
	): Promise<void> {
		const before = notifications;
		notifications = shown;
		if (!(await save(api.PATCH('/v1/users/me/notification-settings', { body: change })))) {
			notifications = before;
		}
	}

	function setChannel(channel: Channel, enabled: boolean): void {
		void notify(
			{ channels: { [channel]: { enabled } } },
			{
				...notifications,
				channels: {
					...notifications.channels,
					[channel]: { ...notifications.channels[channel], enabled }
				}
			}
		);
	}

	function setKind(channel: Channel, kind: Kind, on: boolean): void {
		void notify(
			{ kinds: { [kind]: { [channel]: on } } },
			{
				...notifications,
				kinds: {
					...notifications.kinds,
					[kind]: { ...notifications.kinds[kind], [channel]: on }
				}
			}
		);
	}

	async function setUnits(value: UnitSystem): Promise<void> {
		const before = units;
		units = value;
		if (await save(api.PATCH('/v1/users/me', { body: { unit_system: value } }))) {
			// The numbers everywhere, the menu included, are in the new unit.
			await refreshAll();
		} else {
			units = before;
		}
	}

	// ---- Theme ----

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
		// What waits behind an Undo toast needs the session.
		await settleToasts();
		const answer = await ask(api.DELETE(path));
		// 401: the session was already gone, which is what we wanted.
		if (answer.ok || answer.problem.status === 401) {
			await goto(resolve('/sign-in'), { replace: true });
		} else {
			error = answer.message;
		}
		signingOut = null;
	}

	let deleting = $state(false);

	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const row = 'flex items-center gap-3.5 px-4 py-2 desktop:min-h-row-dense!';
</script>

<PageHeader title="Settings" />
{#if saveError !== null}
	<FormError message={saveError} />
{/if}

<div class="@container">
	<div class="flex flex-col gap-4.5 @2xl:grid @2xl:grid-cols-2 @2xl:items-start @2xl:gap-7">
		<div class="flex flex-col gap-4.5">
			<section aria-labelledby="notifications">
				<h2 id="notifications" class={heading}>Notifications</h2>
				<div class="flex flex-col gap-3">
					{#each channels as { channel, label, note, icon: ChannelIcon } (channel)}
						{const enabled = $derived(notifications.channels[channel].enabled)}
						<div class="segments" role="group" aria-labelledby={`notify-${channel}`}>
							<label class={[row, 'cursor-pointer']}>
								<ChannelIcon size={24} class="flex-none" aria-hidden="true" />
								<span class="min-w-0 flex-1">
									<span id={`notify-${channel}`} class="block font-medium">{label}</span>
									<span class="block truncate text-small text-muted-foreground">{note}</span>
								</span>
								<Switch
									aria-labelledby={`notify-${channel}`}
									checked={enabled}
									onchange={(on: boolean) => {
										setChannel(channel, on);
									}}
								/>
							</label>
							{#each kinds as { kind, label: kindLabel, icon: KindIcon } (kind)}
								<label class={[row, 'bg-panel! pl-13.5', enabled && 'cursor-pointer']}>
									<KindIcon size={20} class="flex-none" aria-hidden="true" />
									<span id={`notify-${channel}-${kind}`} class="min-w-0 flex-1">{kindLabel}</span>
									<Switch
										aria-labelledby={`notify-${channel}-${kind}`}
										checked={enabled && notifications.kinds[kind][channel]}
										disabled={!enabled}
										onchange={(on: boolean) => {
											setKind(channel, kind, on);
										}}
									/>
								</label>
							{/each}
						</div>
					{/each}
					<div class="segments">
						<ComingSoonRow icon={DeviceMobileIcon} title="Push" note="On your phone" />
					</div>
				</div>
			</section>

			<section aria-labelledby="sources">
				<h2 id="sources" class={heading}>Data sources</h2>
				<div class="segments">
					<IntervalsRow integration={data.intervals} />
					<a
						href={resolve('/(app)/rides/import')}
						class={[row, '-outline-offset-2 hover:bg-raised']}
					>
						<UploadSimpleIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="flex-1 font-medium">Import rides</span>
						<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					</a>
					<ComingSoonRow
						icon={BookOpenIcon}
						title="Parts catalog"
						note="Chains, tires, bearings and more"
					/>
				</div>
			</section>
		</div>

		<div class="flex flex-col gap-4.5">
			<section aria-labelledby="units">
				<h2 id="units" class={heading}>Units</h2>
				<Segmented
					label="Units"
					options={[
						{ value: 'metric', label: 'Metric' },
						{ value: 'imperial', label: 'Imperial' }
					]}
					bind:value={() => units, (value) => void setUnits(value)}
				/>
			</section>

			<section aria-labelledby="appearance">
				<h2 id="appearance" class={heading}>Appearance on this device</h2>
				<Segmented
					label="Theme"
					bind:value={theme}
					options={[
						{ value: 'system', label: 'System', icon: MonitorIcon },
						{ value: 'dark', label: 'Dark', icon: MoonIcon },
						{ value: 'light', label: 'Light', icon: SunIcon }
					]}
				/>
			</section>

			<section aria-labelledby="account">
				<h2 id="account" class={heading}>Account</h2>
				<div class="segments">
					<ComingSoonRow icon={EnvelopeSimpleIcon} title="Change email address" />
					<ExportRow />
					{@render leave('/v1/sessions/current', 'Sign out', SignOutIcon)}
					{@render leave('/v1/sessions', 'Sign out on all devices', DevicesIcon)}
					<button
						type="button"
						onclick={() => {
							movePane(() => (deleting = true));
						}}
						class={[row, 'text-left -outline-offset-2 hover:bg-raised']}
					>
						<TrashIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="min-w-0 flex-1">
							<span class="block font-medium">Delete account</span>
							<span class="block text-small text-muted-foreground">Everything, for good</span>
						</span>
					</button>
				</div>
				{#if error !== null}
					<div class="px-4 pt-2"><FormError message={error} /></div>
				{/if}
			</section>

			<section aria-labelledby="about">
				<h2 id="about" class={heading}>About</h2>
				<div class="segments">
					<ComingSoonRow icon={ChatTextIcon} title="Send feedback" />
					{@render external(
						'https://github.com/partcycle-app/partcycle',
						'Open source',
						CodeIcon,
						'The code on GitHub'
					)}
					{#if termsUrl !== ''}
						{@render external(termsUrl, 'Terms of service', FileTextIcon)}
					{/if}
					{#if privacyUrl !== ''}
						{@render external(privacyUrl, 'Privacy policy', ShieldCheckIcon)}
					{/if}
				</div>
				<p class="px-4 pt-2 text-small text-muted-foreground">Version {version}</p>
			</section>
		</div>
	</div>
</div>

{#if deleting}
	<DeleteAccountSheet
		email={data.user.email}
		onclose={() => {
			movePane(() => (deleting = false));
		}}
	/>
{/if}

{#snippet external(href: string, label: string, Icon: typeof CodeIcon, note?: string)}
	<a
		{href}
		rel="external noopener noreferrer"
		target="_blank"
		class={[row, '-outline-offset-2 hover:bg-raised']}
	>
		<Icon size={24} aria-hidden="true" class="flex-none" />
		<span class="flex-1">
			<span class="block font-medium">{label}</span>
			{#if note !== undefined}
				<span class="block text-small text-muted-foreground">{note}</span>
			{/if}
		</span>
		<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
	</a>
{/snippet}

{#snippet leave(path: Sessions, label: string, LeaveIcon: typeof SignOutIcon)}
	<button
		type="button"
		onclick={() => signOut(path)}
		disabled={signingOut !== null}
		aria-busy={signingOut === path}
		class={[row, 'text-left -outline-offset-2 hover:bg-raised']}
	>
		{#if leaving.current && signingOut === path}
			<Ring class="mx-0.5" />
		{:else}
			<LeaveIcon size={24} aria-hidden="true" />
		{/if}
		<span class="font-medium">{label}</span>
	</button>
{/snippet}
