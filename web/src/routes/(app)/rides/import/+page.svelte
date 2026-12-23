<!--
  Import rides: single FIT/GPX/TCX files, or the Strava bulk export once for
  the history. The export is read in the background, so the rider can leave
  and come back to map the bikes, also on another device.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowsClockwiseIcon,
		CaretLeftIcon,
		CheckIcon,
		StackIcon,
		UploadSimpleIcon
	} from 'phosphor-svelte';
	import { onMount } from 'svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, formatShortDate } from '#lib/format.js';
	import {
		defaultChoices,
		failedFiles,
		mappings,
		reportLine,
		uploadForm,
		type Choice
	} from '#lib/import.js';
	import type { PageProps } from './$types';

	type ImportReport = components['schemas']['ImportReport'];
	type StravaImport = components['schemas']['StravaImport'];
	type StravaImportResult = components['schemas']['StravaImportResult'];

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const bikes = $derived(
		data.bikes.filter((b) => b.retired_at === null || b.retired_at === undefined)
	);
	const defaultBike = $derived(bikes.find((b) => b.is_default));

	const sectionTitle =
		'font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase';
	const select =
		'h-11 w-full rounded-lg border border-input bg-surface px-3 text-body outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50';

	// ---- Files (FIT, GPX, TCX) ----

	let fileInput = $state<HTMLInputElement>();
	/** "default", a bike id, or "none" for unassigned. */
	let target = $state('default');
	let uploadShare = $state<number | null>(null);
	let fileError = $state<string | null>(null);
	let lastUpload = $state<{ files: number; report: ImportReport } | null>(null);

	async function uploadFiles(): Promise<void> {
		const files = fileInput?.files;
		if (files === undefined || files === null || files.length === 0) {
			return;
		}
		// Clearing the input below empties this list too.
		const fileCount = files.length;
		const form = new FormData();
		for (const file of files) {
			form.append('files', file);
		}
		if (target === 'none') {
			form.append('unassigned', 'true');
		} else if (target !== 'default') {
			form.append('bike_id', target);
		}
		fileError = null;
		uploadShare = 0;
		const result = await uploadForm('/v1/activities/import', form, (share) => {
			uploadShare = share;
		});
		uploadShare = null;
		if (fileInput !== undefined) {
			fileInput.value = '';
		}
		if ('problem' in result) {
			fileError =
				result.problem.status === 413
					? 'Too much at once: upload at most 100 MB and 2,000 files per batch.'
					: result.problem.code === 'uploads_busy'
						? 'Many riders are uploading right now. Try again in a minute.'
						: (result.problem.detail ?? result.problem.title);
			return;
		}
		lastUpload = { files: fileCount, report: result.data as ImportReport };
	}

	// ---- Strava bulk export ----

	let stravaInput = $state<HTMLInputElement>();
	/** The import on this page, `strava` once it is loaded. */
	let importId = $state<string | null>(null);
	let strava = $state<StravaImport | null>(null);
	/** Asking for `strava` failed; the next try follows. */
	let stalled = $state(false);
	let checks = $state(0);
	let stravaShare = $state<number | null>(null);
	let stravaError = $state<string | null>(null);
	let choices = $state<Record<string, Choice>>({});
	let withoutGear = $state('');
	let applying = $state(false);
	let applied = $state<StravaImportResult | null>(null);

	const stravaErrors: Record<string, string> = {
		not_a_zip: 'That file is not a ZIP. Upload the export as Strava sent it.',
		no_activities_csv: 'The ZIP has no activities.csv. Is it the export from Strava?',
		unknown_csv_layout: 'We could not read this export’s activities.csv.',
		export_too_large: 'The export holds more rides or files than we can read.',
		upload_lost: 'The upload got lost on our side. Please upload it again.',
		internal: 'Reading the export failed on our side.'
	};

	const uploadErrors: Record<string, string> = {
		import_running: 'An export is still being uploaded or read. Wait for it to finish.',
		payload_too_large:
			'The export is over 1 GB. Photos and videos usually make up most of it: delete the media folder from the ZIP and try again.',
		import_storage_full:
			'There is no room for another export right now. Try again in a few minutes.'
	};

	async function refresh(id: string): Promise<void> {
		try {
			const result = await api.GET('/v1/strava-imports/{id}', { params: { path: { id } } });
			if (importId !== id) {
				return;
			}
			if (result.data === undefined) {
				if (result.response.status === 404) {
					// Applied, discarded or expired meanwhile.
					forget();
				} else {
					stalled = true;
				}
				return;
			}
			stalled = false;
			const was = strava?.status;
			strava = result.data;
			if (result.data.status === 'ready' && was !== 'ready' && result.data.summary) {
				choices = defaultChoices(result.data.summary, bikes, new Date());
				withoutGear = defaultBike?.id ?? '';
			}
		} catch {
			stalled = importId === id;
		} finally {
			checks += 1;
		}
	}

	function forget(): void {
		importId = null;
		strava = null;
		stalled = false;
	}

	onMount(() => {
		importId = data.pendingImport;
		if (importId !== null) {
			void refresh(importId);
		}
	});

	// Poll until the export is read, slower while the server does not answer.
	$effect(() => {
		const id = importId;
		if (checks === 0 || id === null || (strava !== null && strava.status !== 'processing')) {
			return;
		}
		const timer = setTimeout(() => void refresh(id), stalled ? 5000 : 1500);
		return () => {
			clearTimeout(timer);
		};
	});

	async function uploadStrava(): Promise<void> {
		const file = stravaInput?.files?.[0];
		if (file === undefined) {
			return;
		}
		const form = new FormData();
		form.append('file', file);
		stravaError = null;
		applied = null;
		stravaShare = 0;
		const result = await uploadForm('/v1/strava-imports', form, (share) => {
			stravaShare = share;
		});
		stravaShare = null;
		if (stravaInput !== undefined) {
			stravaInput.value = '';
		}
		if ('problem' in result) {
			stravaError =
				uploadErrors[result.problem.code ?? ''] ?? result.problem.detail ?? result.problem.title;
			return;
		}
		const created = result.data as StravaImport;
		importId = created.id;
		strava = created;
		checks += 1;
	}

	async function apply(): Promise<void> {
		const current = strava;
		if (current?.summary === null || current?.summary === undefined) {
			return;
		}
		applying = true;
		stravaError = null;
		try {
			const result = await api.POST('/v1/strava-imports/{id}/apply', {
				params: { path: { id: current.id } },
				body: {
					bikes: mappings(current.summary, choices),
					without_gear: withoutGear === '' ? null : withoutGear
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				stravaError = problem.detail ?? problem.title;
				return;
			}
			forget();
			applied = result.data;
		} catch {
			stravaError = offline.detail ?? offline.title;
		} finally {
			applying = false;
		}
	}

	async function discard(): Promise<void> {
		const current = strava;
		if (current === null) {
			return;
		}
		stravaError = null;
		try {
			const result = await api.DELETE('/v1/strava-imports/{id}', {
				params: { path: { id: current.id } }
			});
			if (result.response.ok || result.response.status === 404) {
				forget();
				return;
			}
			stravaError = problemOf(result).title;
		} catch {
			stravaError = offline.detail ?? offline.title;
		}
	}

	const conflicts = $derived(applied?.conflicts ?? lastUpload?.report.conflicts ?? 0);

	const percent = (done: number, total: number): number =>
		total === 0 ? 0 : Math.floor((done / total) * 100);
</script>

<svelte:head>
	<title>Import</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-6 pb-6">
	<a
		href={resolve('/(app)/rides')}
		class="-ml-2 flex min-h-11 w-fit items-center gap-1 rounded-lg px-2 text-link hover:bg-accent"
	>
		<CaretLeftIcon size={18} weight="bold" aria-hidden="true" /> Rides
	</a>
	<h1 class="text-heading font-heading tracking-tight">Import</h1>

	{#if stravaShare !== null || strava?.status === 'processing'}
		{@const share =
			stravaShare !== null
				? Math.floor(stravaShare * 100)
				: percent(strava?.progress?.files_done ?? 0, strava?.progress?.files_total ?? 0)}
		<section class="flex flex-col gap-2 rounded-lg border bg-card p-4" aria-label="Strava export">
			<div class="flex items-center gap-2">
				<ArrowsClockwiseIcon size={20} aria-hidden="true" />
				<span class="flex-1 text-lead font-semibold">
					{stravaShare !== null ? 'Uploading Strava export' : 'Reading Strava export'}
				</span>
				<span class="font-mono font-bold tabular-nums">{share} %</span>
			</div>
			<svg
				role="progressbar"
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={share}
				aria-label="Strava export"
				viewBox="0 0 100 2"
				preserveAspectRatio="none"
				class="h-2 w-full overflow-hidden rounded-full"
			>
				<rect width="100" height="2" class="fill-border" />
				<rect width={share} height="2" class="fill-brand" />
			</svg>
			<p class="text-small text-muted-foreground">
				{#if stravaShare !== null}
					Keep this page open until the upload is done.
				{:else if (strava?.progress?.files_total ?? 0) > 0}
					<span class="font-mono tabular-nums">
						{strava?.progress?.files_done.toLocaleString('en-US')} of {strava?.progress?.files_total.toLocaleString(
							'en-US'
						)} files
					</span> · you can leave and come back.
				{:else}
					Unpacking · you can leave and come back.
				{/if}
			</p>
		</section>
	{:else if strava?.status === 'failed'}
		<section role="alert" class="flex flex-col gap-2 rounded-lg border border-destructive p-4">
			<p class="font-semibold">The Strava export could not be read</p>
			<p class="text-small text-muted-foreground">
				{stravaErrors[strava.error ?? ''] ?? 'Something went wrong.'}
			</p>
			<Button variant="outline" onclick={discard} class="w-fit">Dismiss</Button>
		</section>
	{:else if strava?.status === 'ready' && strava.summary}
		{@const summary = strava.summary}
		<section
			class="flex flex-col gap-3 rounded-lg border bg-card p-4"
			aria-labelledby="strava-ready"
		>
			<h2 id="strava-ready" class="text-lead font-bold">Strava export: {summary.rides} rides</h2>
			<p class="-mt-2 text-small text-muted-foreground">
				{[
					summary.already_imported > 0 ? `${String(summary.already_imported)} already here` : '',
					summary.conflicts > 0 ? `${String(summary.conflicts)} overlap other rides` : '',
					summary.not_rides > 0 ? `${String(summary.not_rides)} other sports left out` : '',
					summary.implausible > 0
						? `${String(summary.implausible)} with impossible values left out`
						: ''
				]
					.filter(Boolean)
					.join(' · ') || 'Choose where each bike’s rides go.'}
			</p>
			{#each summary.bikes.filter((b) => b.rides > 0) as bike (bike.key)}
				<div class="flex flex-col gap-1.5 border-t pt-3">
					<label for={`map-${bike.key}`} class="font-semibold">{bike.key}</label>
					<p class="-mt-1 text-small text-muted-foreground">
						{bike.rides}
						{bike.rides === 1 ? 'ride' : 'rides'} · {formatDistance(
							bike.distance,
							units
						)}{bike.last_ride_at ? ` · last ${formatShortDate(new Date(bike.last_ride_at))}` : ''}
					</p>
					<select
						id={`map-${bike.key}`}
						class={select}
						value={choices[bike.key]}
						onchange={(e) => (choices[bike.key] = e.currentTarget.value as Choice)}
					>
						<option value="create">Add as new bike</option>
						<option value="create_retired">Add as retired bike (gone)</option>
						{#each bikes as own (own.id)}
							<option value={`bike:${own.id}`}>Rides go to {own.name}</option>
						{/each}
						<option value="unassigned">Import without a bike</option>
					</select>
				</div>
			{/each}
			{#if summary.without_gear > 0}
				<div class="flex flex-col gap-1.5 border-t pt-3">
					<label for="map-without-gear" class="font-semibold">Rides without a bike</label>
					<p class="-mt-1 text-small text-muted-foreground">
						{summary.without_gear}
						{summary.without_gear === 1 ? 'ride' : 'rides'} had no bike in Strava
					</p>
					<select id="map-without-gear" class={select} bind:value={withoutGear}>
						<option value="">Leave without a bike</option>
						{#each bikes as own (own.id)}
							<option value={own.id}>Rides go to {own.name}</option>
						{/each}
					</select>
				</div>
			{/if}
			<p class="text-small text-muted-foreground">
				New bikes come without parts; add them on the bike page later.
			</p>
			<div class="flex gap-2">
				<Button onclick={apply} disabled={applying} class="flex-1">
					<CheckIcon aria-hidden="true" />
					{applying ? 'Importing…' : 'Import rides'}
				</Button>
				<Button variant="outline" onclick={discard} disabled={applying}>Discard</Button>
			</div>
		</section>
	{/if}
	{#if stalled}
		<p role="status" class="text-small text-muted-foreground">
			No answer from the server about your Strava export. Trying again…
		</p>
	{/if}
	{#if stravaError !== null}
		<p role="alert" class="text-small text-destructive">{stravaError}</p>
	{/if}

	<h2 class={`${sectionTitle} mt-2`}>Add rides</h2>

	<section
		class="flex items-center gap-3 rounded-lg border bg-card p-4"
		aria-labelledby="strava-title"
	>
		<div class="min-w-0 flex-1">
			<h3 id="strava-title" class="text-lead font-semibold">Strava bulk export</h3>
			<p class="text-small text-muted-foreground">
				The .zip from Strava’s “Download your account data” · your whole history once · bikes from
				bikes.csv
			</p>
		</div>
		<input
			bind:this={stravaInput}
			id="strava-file"
			type="file"
			accept=".zip,application/zip"
			class="sr-only"
			onchange={uploadStrava}
			disabled={importId !== null || stravaShare !== null}
		/>
		<Button
			variant="outline"
			onclick={() => stravaInput?.click()}
			disabled={importId !== null || stravaShare !== null}
			aria-label="Upload Strava export"
		>
			<UploadSimpleIcon aria-hidden="true" /> Upload
		</Button>
	</section>

	<section class="flex flex-col gap-3 rounded-lg border bg-card p-4" aria-labelledby="files-title">
		<div class="flex items-center gap-3">
			<div class="min-w-0 flex-1">
				<h3 id="files-title" class="text-lead font-semibold">FIT, GPX or TCX files</h3>
				<p class="text-small text-muted-foreground">Single rides from a device or app</p>
			</div>
			<input
				bind:this={fileInput}
				id="ride-files"
				type="file"
				multiple
				accept=".fit,.gpx,.tcx,.gz"
				class="sr-only"
				onchange={uploadFiles}
			/>
			<Button
				variant="outline"
				onclick={() => fileInput?.click()}
				disabled={uploadShare !== null}
				aria-label="Upload ride files"
			>
				<UploadSimpleIcon aria-hidden="true" />
				{uploadShare === null ? 'Upload' : `${String(Math.floor(uploadShare * 100))} %`}
			</Button>
		</div>
		{#if bikes.length > 0}
			<div class="flex items-center gap-2">
				<label for="ride-bike" class="flex-none text-small text-muted-foreground">
					Rides go to
				</label>
				<select id="ride-bike" class={select} bind:value={target}>
					<option value="default">
						{defaultBike === undefined
							? 'No bike (no default bike)'
							: `${defaultBike.name} (default)`}
					</option>
					{#each bikes.filter((b) => !b.is_default) as bike (bike.id)}
						<option value={bike.id}>{bike.name}</option>
					{/each}
					<option value="none">No bike</option>
				</select>
			</div>
		{/if}
		{#if fileError !== null}
			<p role="alert" class="text-small text-destructive">{fileError}</p>
		{/if}
	</section>

	<p class="text-small text-muted-foreground">
		Rides that are already here are skipped, so uploading the same files twice is harmless.
	</p>

	{#if lastUpload !== null || applied !== null}
		<h2 class={`${sectionTitle} mt-2`}>Last import</h2>
		<section class="flex flex-col gap-1.5 rounded-lg border bg-card p-4" aria-label="Last import">
			{#if applied !== null}
				<p class="font-semibold">Strava export</p>
				<p class="flex items-center gap-1.5 text-small text-muted-foreground">
					<CheckIcon size={16} weight="bold" aria-hidden="true" />
					{reportLine(applied)}
				</p>
				{#if applied.bikes.some((b) => b.created)}
					<a href={resolve('/(app)')} class="text-small font-semibold text-link">
						{applied.bikes.filter((b) => b.created).length} new bikes in the garage
					</a>
				{/if}
			{:else if lastUpload !== null}
				<p class="font-semibold">
					File upload · {lastUpload.files}
					{lastUpload.files === 1 ? 'file' : 'files'}
				</p>
				<p class="flex items-center gap-1.5 text-small text-muted-foreground">
					<CheckIcon size={16} weight="bold" aria-hidden="true" />
					{reportLine(lastUpload.report)}
				</p>
				{#each failedFiles(lastUpload.report) as line (line)}
					<p class="text-small text-destructive">{line}</p>
				{/each}
			{/if}
			{#if conflicts > 0}
				<a
					href={resolve('/(app)/rides')}
					class="flex min-h-11 items-center gap-1.5 font-semibold text-link"
				>
					<StackIcon size={18} aria-hidden="true" />
					{conflicts}
					{conflicts === 1 ? 'ride' : 'rides'} to resolve
				</a>
			{/if}
		</section>
	{/if}
</main>
