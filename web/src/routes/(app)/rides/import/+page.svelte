<!--
  Import rides: single FIT/GPX/TCX files, or the Strava bulk export once for
  the history. The export is read in the background, so the rider can leave
  and come back to map the bikes, also on another device. Files can also be
  dropped anywhere on the page.
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		BicycleIcon,
		CaretRightIcon,
		CheckIcon,
		ClockCounterClockwiseIcon,
		PathIcon,
		StackIcon,
		UploadSimpleIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import SidePane from '#lib/components/app/side-pane.svelte';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import { IntervalsRow } from '#lib/components/intervals/index.js';
	import BikeMatch from '#lib/components/ride/bike-match.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Select from '#lib/components/ui/select.svelte';
	import { formatBytes, formatDistance, formatShortDate } from '#lib/format.js';
	import {
		defaultChoices,
		mapping,
		mappings,
		mergeReports,
		reportRows,
		uploadForm,
		type Choice
	} from '#lib/import.js';
	import type { BikeType } from '#lib/bike-type.js';
	import { cn } from '#lib/utils.js';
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

	// Wide screens with a mouse: the ways in are a pane with a field to drop files on.
	const wide = new MediaQuery('min-width: 80rem');

	// ---- Files (FIT, GPX, TCX) ----

	let fileInput = $state<HTMLInputElement>();
	/** "default", a bike id, or "none" for unassigned. */
	let target = $state('default');
	let uploadShare = $state<number | null>(null);
	let fileError = $state<string | null>(null);
	let lastUpload = $state<{ files: number; report: ImportReport } | null>(null);

	/** Added while others upload; each keeps the bike chosen for it. */
	let waiting = $state.raw<{ files: File[]; target: string }[]>([]);
	const waitingFiles = $derived(waiting.reduce((sum, batch) => sum + batch.files.length, 0));

	/** "Uploading 40 %, then 3 more" */
	const uploading = $derived(
		`Uploading ${String(Math.floor((uploadShare ?? 0) * 100))} %${waitingFiles === 0 ? '' : `, then ${String(waitingFiles)} more`}`
	);

	async function uploadFiles(files: File[]): Promise<void> {
		if (files.length === 0) {
			return;
		}
		waiting = [...waiting, { files, target }];
		if (uploadShare !== null) {
			return;
		}
		fileError = null;
		applied = null;
		lastUpload = null;
		let imported = false;
		for (let batch = waiting[0]; batch !== undefined; batch = waiting[0]) {
			waiting = waiting.slice(1);
			imported = (await uploadBatch(batch.files, batch.target)) || imported;
		}
		uploadShare = null;
		if (imported) {
			await refreshAll();
		}
	}

	async function uploadBatch(files: File[], bike: string): Promise<boolean> {
		const form = new FormData();
		for (const file of files) {
			form.append('files', file);
		}
		if (bike === 'none') {
			form.append('unassigned', 'true');
		} else if (bike !== 'default') {
			form.append('bike_id', bike);
		}
		uploadShare = 0;
		const result = await uploadForm('/v1/activities/import', form, (share) => {
			uploadShare = share;
		});
		if ('problem' in result) {
			fileError =
				result.problem.status === 413
					? 'Too much at once: upload at most 100 MB and 2,000 files per batch.'
					: result.problem.code === 'uploads_busy'
						? 'Many riders are uploading right now. Try again in a minute.'
						: (result.problem.detail ?? result.problem.title);
			return false;
		}
		const report = result.data as ImportReport;
		lastUpload =
			lastUpload === null
				? { files: files.length, report }
				: {
						files: lastUpload.files + files.length,
						report: mergeReports(lastUpload.report, report)
					};
		return true;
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
	/** Types of the new bikes, by the same keys. */
	let types = $state<Record<string, BikeType | undefined>>({});
	let withoutGear = $state<Choice | undefined>('unassigned');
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

	const maxExport = $derived(
		data.maxExportBytes === null ? null : formatBytes(data.maxExportBytes)
	);
	const uploadErrors: Record<string, string> = $derived({
		import_running: 'An export is still being uploaded or read. Wait for it to finish.',
		payload_too_large: `The ZIP is ${maxExport === null ? 'too large' : `over ${maxExport}`}. Delete the “media” folder from it and try again: it holds your photos and videos, and we don’t need them.`,
		import_storage_full:
			'There is no room for another export right now. Try again in a few minutes.'
	});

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
				choices = defaultChoices(result.data.summary, data.bikes, new Date());
				types = {};
				withoutGear = defaultBike === undefined ? 'unassigned' : `bike:${defaultBike.id}`;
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

	async function uploadStrava(file: File): Promise<void> {
		if (importId !== null || stravaShare !== null) {
			stravaError = uploadErrors.import_running ?? null;
			return;
		}
		// Known before the upload, which can take long.
		if (data.maxExportBytes !== null && file.size > data.maxExportBytes) {
			stravaError = uploadErrors.payload_too_large ?? null;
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
					bikes: mappings(current.summary, choices, types),
					without_gear: mapping('', withoutGear ?? 'unassigned').bike_id ?? null
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				stravaError = problem.detail ?? problem.title;
				return;
			}
			forget();
			lastUpload = null;
			applied = result.data;
		} catch {
			stravaError = offline.detail ?? offline.title;
		} finally {
			applying = false;
		}
		// The new bikes, for the menu and the choices here.
		if (applied !== null) {
			await refreshAll();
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
			const problem = problemOf(result);
			stravaError = problem.detail ?? problem.title;
		} catch {
			stravaError = offline.detail ?? offline.title;
		}
	}

	/** A ZIP is the Strava export, everything else single rides. */
	function add(list: FileList | null | undefined): void {
		const files = [...(list ?? [])];
		const zip = files.find((file) => file.name.toLowerCase().endsWith('.zip'));
		if (zip !== undefined) {
			void uploadStrava(zip);
		}
		void uploadFiles(files.filter((file) => !file.name.toLowerCase().endsWith('.zip')));
	}

	/** From a file dialog; emptied so that the same file can be chosen again. */
	function chosen(event: Event & { currentTarget: HTMLInputElement }): void {
		add(event.currentTarget.files);
		event.currentTarget.value = '';
	}

	// ---- Dropping files ----

	let dragging = $state(false);

	function dragOver(event: DragEvent): void {
		if (event.dataTransfer?.types.includes('Files') === true) {
			event.preventDefault();
			dragging = true;
		}
	}

	function drop(event: DragEvent): void {
		dragging = false;
		if (event.dataTransfer?.types.includes('Files') === true) {
			event.preventDefault();
			add(event.dataTransfer.files);
		}
	}

	const conflicts = $derived(applied?.conflicts ?? lastUpload?.report.conflicts ?? 0);

	const newBikes = $derived(applied?.bikes.filter((b) => b.created).length ?? 0);
	const rows = $derived(
		applied !== null
			? reportRows(applied, 'the Strava export')
			: lastUpload !== null
				? reportRows(
						lastUpload.report,
						lastUpload.files === 1 ? '1 file' : `${String(lastUpload.files)} files`
					)
				: []
	);
	const stravaSteps = [
		'In Strava’s settings on the web, open “My Account” and then “Download or Delete Your Account”.',
		'Request your archive. Strava sends the link by email, often after a few hours.',
		'Drop the ZIP on this page as it is.'
	];
	const rowIcons = {
		added: CheckIcon,
		there: StackIcon,
		other: PathIcon,
		failed: WarningIcon
	} as const;

	const percent = (done: number, total: number): number =>
		total === 0 ? 0 : Math.floor((done / total) * 100);
</script>

<svelte:head>
	<title>Import</title>
</svelte:head>

<svelte:window
	ondragover={dragOver}
	ondragleave={(event: DragEvent) => {
		// Only when it leaves the window, not from one element to the next.
		dragging = event.relatedTarget !== null;
	}}
	ondrop={drop}
/>

{#snippet busyCard()}
	{const share = $derived(
		stravaShare !== null
			? Math.floor(stravaShare * 100)
			: percent(strava?.progress?.files_done ?? 0, strava?.progress?.files_total ?? 0)
	)}
	<section class="flex flex-col gap-3 rounded-xl bg-card px-4 py-4.5" aria-label="Strava export">
		<div class="flex items-baseline gap-3 text-lead font-semibold">
			<h2 class="flex-1">
				{stravaShare !== null ? 'Uploading Strava export' : 'Reading Strava export'}
			</h2>
			<span>{share} %</span>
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
			<rect width="100" height="2" class="fill-track" />
			<rect width={share} height="2" class="fill-foreground" />
		</svg>
		<p class="text-small text-muted-foreground">
			{#if stravaShare !== null}
				Keep this page open until the upload is done.
			{:else if (strava?.progress?.files_total ?? 0) > 0}
				{strava?.progress?.files_done.toLocaleString('en-US')} of {strava?.progress?.files_total.toLocaleString(
					'en-US'
				)} files. You can leave and come back.
			{:else}
				Unpacking. You can leave and come back.
			{/if}
		</p>
	</section>
{/snippet}

{#snippet destination()}
	<Select id="ride-bike" class="min-w-0 flex-1" bind:value={target}>
		<option value="default">
			{defaultBike === undefined ? 'No bike' : `${defaultBike.name} (default)`}
		</option>
		{#each bikes.filter((b) => !b.is_default) as bike (bike.id)}
			<option value={bike.id}>{bike.name}</option>
		{/each}
		{#if defaultBike !== undefined}
			<option value="none">No bike</option>
		{/if}
	</Select>
{/snippet}

{#snippet sizeHint()}
	{maxExport === null ? '' : `The ZIP can be up to ${maxExport}.`}
	If yours is too large, delete the “media” folder from it. It holds your photos and videos, takes up
	most of the space, and we don’t need it.
{/snippet}

{#snippet intervals()}
	<IntervalsRow integration={data.intervals} />
{/snippet}

<!-- The file dialogs; the buttons that open them are below. -->
<input
	bind:this={stravaInput}
	id="strava-file"
	type="file"
	accept=".zip,application/zip"
	class="hidden"
	onchange={chosen}
/>
<input
	bind:this={fileInput}
	id="ride-files"
	type="file"
	multiple
	accept={wide.current ? '.fit,.gpx,.tcx,.gz,.zip' : '.fit,.gpx,.tcx,.gz'}
	class="hidden"
	onchange={chosen}
/>

<main
	class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 xl:mx-0 xl:max-w-none xl:px-7 xl:pt-5 xl:pr-93 2xl:pr-105"
>
	<PageHeader
		title="Import"
		back={{ href: resolve('/(app)/rides'), label: 'Rides', phone: true }}
	/>

	{#if stravaShare !== null || strava?.status === 'processing'}
		{@render busyCard()}
	{:else if strava?.status === 'failed'}
		<section role="alert" class="flex flex-col gap-1 rounded-xl bg-card px-4 py-4">
			<h2 class="text-lead font-semibold text-destructive">The Strava export could not be read</h2>
			<p class="text-muted-foreground">
				{stravaErrors[strava.error ?? ''] ?? 'Something went wrong.'}
			</p>
			<Button variant="tonal" onclick={discard} class="mt-2 w-fit">Dismiss</Button>
		</section>
	{:else if strava?.status === 'ready' && strava.summary}
		{const summary = $derived(strava.summary)}
		<section class="flex flex-col gap-3" aria-labelledby="strava-ready">
			<div class="px-4">
				<h2 id="strava-ready" class="text-lead font-semibold">
					Strava export: {summary.rides.toLocaleString('en-US')}
					{summary.rides === 1 ? 'ride' : 'rides'}
				</h2>
				<p class="text-small text-muted-foreground">
					{[
						'Choose where the rides of each bike go.',
						summary.already_imported > 0 ? `${String(summary.already_imported)} already here.` : '',
						summary.conflicts > 0 ? `${String(summary.conflicts)} overlap other rides.` : '',
						summary.not_rides > 0 ? `${String(summary.not_rides)} other sports left out.` : '',
						summary.implausible > 0
							? `${String(summary.implausible)} with impossible values left out.`
							: ''
					]
						.filter(Boolean)
						.join(' ')}
				</p>
			</div>
			<div class="segments">
				{#each summary.bikes.filter((b) => b.rides > 0) as bike (bike.key)}
					<BikeMatch
						id={`map-${bike.key}`}
						name={bike.key}
						note={[
							bike.rides === 1 ? '1 ride' : `${bike.rides.toLocaleString('en-US')} rides`,
							formatDistance(bike.distance, units),
							bike.last_ride_at ? `last ${formatShortDate(new Date(bike.last_ride_at))}` : ''
						]
							.filter(Boolean)
							.join(', ')}
						bikes={data.bikes}
						create
						bind:value={choices[bike.key]}
						bind:type={types[bike.key]}
					/>
				{/each}
				{#if summary.without_gear > 0}
					<BikeMatch
						id="map-without-gear"
						name="Rides without a bike"
						note={summary.without_gear === 1
							? '1 ride had no bike in Strava'
							: `${summary.without_gear.toLocaleString('en-US')} rides had no bike in Strava`}
						{bikes}
						perRide
						bind:value={withoutGear}
					/>
				{/if}
			</div>
			<p class="px-4 text-small text-muted-foreground">
				New bikes come without parts. You can change their name and type later.
			</p>
			<div class="flex gap-2">
				<Button
					size="lg"
					onclick={apply}
					loading={applying}
					class="flex-1 sm:flex-none desktop:h-dense desktop:text-small"
				>
					<CheckIcon aria-hidden="true" />
					Import rides
				</Button>
				<Button
					size="lg"
					variant="tonal"
					onclick={discard}
					disabled={applying}
					class="desktop:h-dense desktop:text-small"
				>
					Discard
				</Button>
			</div>
		</section>
	{/if}
	{#if stalled}
		<p role="status" class="px-4 text-small text-muted-foreground">
			No answer from the server about your Strava export. Trying again…
		</p>
	{/if}
	{#if stravaError !== null}
		<FormError message={stravaError} />
	{/if}

	{#if wide.current}
		<SidePane aria-labelledby="add-rides" class="gap-4 p-6 text-small">
			<h2 id="add-rides" class="text-title font-semibold">Add rides</h2>
			<div
				class={cn(
					'flex flex-col items-center rounded-xl border-2 border-dashed border-border-strong px-6 py-10 text-center',
					dragging && 'border-foreground bg-raised'
				)}
			>
				<UploadSimpleIcon size={32} aria-hidden="true" />
				<p class="mt-2.5 text-lead font-semibold">Drop files here</p>
				<p class="mt-1 mb-4.5 text-muted-foreground">FIT, GPX, TCX or a Strava ZIP</p>
				<Button
					variant={strava?.status === 'ready' ? 'tonal' : 'default'}
					onclick={() => fileInput?.click()}
					loading={uploadShare !== null}
				>
					{uploadShare === null ? 'Choose files' : uploading}
				</Button>
			</div>
			{#if bikes.length > 0}
				<div class="flex items-center gap-3">
					<label for="ride-bike" class="text-muted-foreground">Rides go to</label>
					{@render destination()}
				</div>
			{/if}
			{#if fileError !== null}
				<FormError message={fileError} />
			{/if}

			<p class="text-muted-foreground">
				Rides that are already here are skipped. We keep the numbers of each ride, not the track.
			</p>

			<section aria-labelledby="automatic">
				<h3 id="automatic" class="pb-2 font-medium">Automatic</h3>
				<div class="segments">{@render intervals()}</div>
			</section>
		</SidePane>
	{:else}
		<section aria-labelledby="add-rides">
			<h2 id="add-rides" class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
				Add rides
			</h2>
			<div class="segments">
				<button
					type="button"
					onclick={() => stravaInput?.click()}
					disabled={importId !== null || stravaShare !== null}
					class="flex items-center gap-3.5 px-4 py-2.5 text-left -outline-offset-2 hover:bg-raised disabled:opacity-50"
				>
					<UploadSimpleIcon size={24} aria-hidden="true" class="flex-none" />
					<span class="min-w-0 flex-1">
						<span class="block font-medium">Strava export (ZIP)</span>
						<span class="block text-small text-muted-foreground">
							All past rides and bikes, once
						</span>
					</span>
					<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
				</button>
				<button
					type="button"
					onclick={() => fileInput?.click()}
					disabled={uploadShare !== null}
					class="flex items-center gap-3.5 px-4 py-2.5 text-left -outline-offset-2 hover:bg-raised"
				>
					<PathIcon size={24} aria-hidden="true" class="flex-none" />
					<span class="min-w-0 flex-1">
						<span class="block font-medium">FIT, GPX or TCX files</span>
						<span class="block text-small text-muted-foreground">
							{uploadShare === null ? 'Single rides from a device' : uploading}
						</span>
					</span>
					<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
				</button>
				{#if bikes.length > 0}
					<div class="flex items-center gap-3.5 px-4 py-2">
						<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
						<label for="ride-bike" class="flex-none font-medium">Rides go to</label>
						{@render destination()}
					</div>
				{/if}
				{@render intervals()}
			</div>
			{#if fileError !== null}
				<div class="px-4 pt-2"><FormError message={fileError} /></div>
			{/if}
			<p class="px-4 pt-2 text-small text-muted-foreground">
				Get the export in Strava under “Download your account data”. Rides that are already here are
				skipped.
			</p>
			<p class="px-4 pt-2 text-small text-muted-foreground">{@render sizeHint()}</p>
		</section>
	{/if}

	{#if wide.current && rows.length === 0 && importId === null && stravaShare === null}
		<section aria-labelledby="strava-steps">
			<h2 id="strava-steps" class="px-4 text-lead font-semibold">Bring your Strava history</h2>
			<p class="px-4 pb-3 text-small text-muted-foreground">
				Once, with all past rides. You choose where the rides of each bike go.
			</p>
			<ol class="segments text-small">
				{#each stravaSteps as step, i (step)}
					<li class="flex min-h-row-dense! items-center gap-4 px-4 py-2.5">
						<span class="w-4 flex-none text-center font-semibold" aria-hidden="true">{i + 1}</span>
						{step}
					</li>
				{/each}
			</ol>
			<p class="px-4 pt-3 text-small text-muted-foreground">{@render sizeHint()}</p>
		</section>
	{/if}

	{#if rows.length > 0}
		<section aria-labelledby="last-import">
			<h2 id="last-import" class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
				Last import
			</h2>
			<div class="segments">
				{#each rows as row (row.kind)}
					{const RowIcon = $derived(rowIcons[row.kind])}
					<div class="flex items-center gap-3.5 px-4 py-2.5">
						<RowIcon size={24} aria-hidden="true" class="flex-none" />
						<div class="min-w-0">
							<p class="font-medium">{row.title}</p>
							<p
								class={[
									'text-small wrap-anywhere whitespace-pre-line',
									row.kind === 'failed' ? 'text-destructive' : 'text-muted-foreground'
								]}
							>
								{row.note}
							</p>
						</div>
					</div>
				{/each}
				{#if newBikes > 0}
					<a
						href={resolve('/(app)')}
						class="flex items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
					>
						<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="min-w-0 flex-1 font-medium">
							{newBikes === 1 ? '1 new bike' : `${String(newBikes)} new bikes`} in the garage
						</span>
						<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					</a>
				{/if}
				{#if conflicts > 0}
					<a
						href={resolve('/(app)/rides')}
						class="flex items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
					>
						<PathIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="min-w-0 flex-1 font-medium">
							{conflicts === 1
								? 'Same ride twice, pick one'
								: `${String(conflicts)} rides recorded twice`}
						</span>
						<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					</a>
				{/if}
			</div>
		</section>
	{/if}

	{#if wide.current}
		<section aria-labelledby="earlier-imports">
			<h2 id="earlier-imports" class="px-4 pt-1.5 pb-2 text-lead font-semibold">Earlier imports</h2>
			<div class="segments text-small">
				<ComingSoonRow
					icon={ClockCounterClockwiseIcon}
					title="What each import brought"
					note="Files, added and skipped rides"
				/>
			</div>
		</section>
	{/if}
</main>
