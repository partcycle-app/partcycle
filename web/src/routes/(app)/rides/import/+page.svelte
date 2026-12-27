<!--
  Import rides: single FIT/GPX/TCX files, or the Strava bulk export once for
  the history. The export is read in the background, so the rider can leave
  and come back to map the bikes, also on another device. Files can also be
  dropped anywhere on the page.
-->
<script lang="ts">
	import { ClockCounterClockwiseIcon } from 'phosphor-svelte';
	import { onMount, untrack } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import AddRidesList from '#lib/components/imports/add-rides-list.svelte';
	import AddRidesPane from '#lib/components/imports/add-rides-pane.svelte';
	import LastImport from '#lib/components/imports/last-import.svelte';
	import StravaFailed from '#lib/components/imports/strava-failed.svelte';
	import StravaMatch from '#lib/components/imports/strava-match.svelte';
	import StravaProgress from '#lib/components/imports/strava-progress.svelte';
	import StravaSteps from '#lib/components/imports/strava-steps.svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import { FileUpload } from '#lib/imports/file-upload.svelte.js';
	import { reportRows } from '#lib/imports/import.js';
	import { StravaExport } from '#lib/imports/strava-export.svelte.js';
	import { active } from '#lib/shared/data.js';
	import { wide } from '#lib/shared/wide.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const bikes = $derived(active(data.bikes));

	const files = new FileUpload();
	const strava = new StravaExport(
		() => data.bikes,
		untrack(() => data.maxExportBytes)
	);
	let target = $state('default');

	onMount(() => {
		if (data.pendingImport !== null) {
			strava.resume(data.pendingImport);
		}
	});
	$effect(() => strava.poll());

	let stravaInput = $state<HTMLInputElement>();
	let fileInput = $state<HTMLInputElement>();

	const isZip = (file: File): boolean => file.name.toLowerCase().endsWith('.zip');

	/** A ZIP is the Strava export, everything else single rides. */
	function add(list: FileList | null | undefined): void {
		const all = [...(list ?? [])];
		const zip = all.find(isZip);
		if (zip !== undefined) {
			void strava.upload(zip);
		}
		void upload(all.filter((file) => !isZip(file)));
	}

	async function upload(rides: File[]): Promise<void> {
		if (rides.length > 0 && !files.busy) {
			strava.applied = null;
		}
		if (await files.upload(rides, target)) {
			await refreshAll();
		}
	}

	async function apply(): Promise<void> {
		if (await strava.apply()) {
			files.last = null;
			// The new bikes, for the menu and the choices here.
			await refreshAll();
		}
	}

	/** From a file dialog; emptied so that the same file can be chosen again. */
	function chosen(event: Event & { currentTarget: HTMLInputElement }): void {
		add(event.currentTarget.files);
		event.currentTarget.value = '';
	}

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

	const { applied } = $derived(strava);
	const { last } = $derived(files);
	const rows = $derived(
		applied !== null
			? reportRows(applied, 'the Strava export')
			: last !== null
				? reportRows(last.report, last.files === 1 ? '1 file' : `${String(last.files)} files`)
				: []
	);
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

	{#if strava.busy}
		<StravaProgress {strava} />
	{:else if strava.current?.status === 'failed'}
		<StravaFailed {strava} />
	{:else if strava.current?.status === 'ready' && strava.current.summary}
		<StravaMatch
			{strava}
			summary={strava.current.summary}
			bikes={data.bikes}
			{units}
			onapply={() => void apply()}
		/>
	{/if}
	{#if strava.stalled}
		<p role="status" class="px-4 text-small text-muted-foreground">
			No answer from the server about your Strava export. Trying again…
		</p>
	{/if}
	{#if strava.error !== null}
		<FormError message={strava.error} />
	{/if}

	{#if wide.current}
		<AddRidesPane
			{bikes}
			{files}
			{strava}
			bind:target
			{dragging}
			choose={() => fileInput?.click()}
			intervals={data.intervals}
		/>
	{:else}
		<AddRidesList
			{bikes}
			{files}
			{strava}
			bind:target
			choose={() => fileInput?.click()}
			chooseExport={() => stravaInput?.click()}
			intervals={data.intervals}
		/>
	{/if}

	{#if wide.current && rows.length === 0 && strava.free}
		<StravaSteps maxSize={strava.maxSize} />
	{/if}

	{#if rows.length > 0}
		<LastImport
			{rows}
			newBikes={applied?.bikes.filter((b) => b.created).length ?? 0}
			conflicts={applied?.conflicts ?? last?.report.conflicts ?? 0}
		/>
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
