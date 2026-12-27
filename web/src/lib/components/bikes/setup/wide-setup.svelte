<!--
  Setting up a bike on one page, for wide screens: the kind of bike and its
  parts with their reminders, and in the pane the bike itself (`fields`), what
  is added and the button. Phones do the same in steps.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Kbd from '#lib/components/ui/kbd.svelte';
	import { drawnAs, type WheelSide } from '#lib/parts/drawn.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { backOnClick } from '#lib/shared/way-back.js';
	import type { UsualStart } from '#lib/bikes/setup.js';
	import BuildCards from './build-cards.svelte';
	import SetupTable from './setup-table.svelte';

	let {
		setup,
		builds,
		title,
		back,
		bike,
		usual,
		units,
		submit,
		saving,
		error,
		onsubmit,
		fields
	}: {
		setup: BikeSetup;
		builds: components['schemas']['CatalogBuild'][];
		title: string;
		/** Where "Back" and "Cancel" lead. */
		back: { href: string };
		/** The bike's name, empty while it has none. */
		bike: string;
		usual: UsualStart;
		units: UnitSystem;
		/** Label of the button. */
		submit: string;
		saving: boolean;
		error: string | null;
		onsubmit: () => void;
		/** What to fill in about the bike itself. */
		fields: Snippet;
	} = $props();

	let pane: HTMLElement | undefined = $state();
	let hovered = $state<string | null>(null);

	const drawn = $derived(
		setup.added.flatMap(({ path, type }) => {
			const side: WheelSide | null = path.startsWith('front_wheel/')
				? 'front'
				: path.startsWith('rear_wheel/')
					? 'rear'
					: null;
			const place = drawnAs(type, path.split('/').at(-1) ?? null, side);
			return place === null ? [] : [{ id: path, drawn: place, status: 'ok' as const }];
		})
	);

	function onkeydown(event: KeyboardEvent): void {
		if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.isComposing) {
			event.preventDefault();
			pane?.querySelector('form')?.requestSubmit();
		}
	}
</script>

<svelte:window {onkeydown} />

<main class="px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small">
	<div class="flex flex-col gap-5">
		<PageHeader {title} {back} />
		<fieldset>
			<legend class="sr-only">What kind of bike?</legend>
			<BuildCards
				{builds}
				chosen={setup.buildId}
				onchoose={(id: string) => {
					setup.choose(id);
				}}
			/>
		</fieldset>
		<SetupTable
			{setup}
			{usual}
			{bike}
			{units}
			onhover={(path: string | null) => (hovered = path)}
		/>
	</div>

	<SidePane bind:element={pane} aria-labelledby="your-bike" class="px-6 pt-5 desktop:text-small">
		<form
			class="flex flex-1 flex-col gap-4"
			novalidate
			onsubmit={(event: SubmitEvent) => {
				event.preventDefault();
				if (!saving) {
					onsubmit();
				}
			}}
		>
			<h2 id="your-bike" class="text-title font-semibold wrap-anywhere">
				{bike === '' ? 'Your bike' : bike}
			</h2>
			{#if setup.build !== undefined}
				<BikeDrawing
					drawing={setup.build.bike_type}
					parts={drawn}
					lit={new Set(hovered === null ? [] : [hovered])}
				/>
			{/if}
			{@render fields()}
			<dl class="segments *:flex *:min-h-row-dense *:items-center *:justify-between *:gap-4 *:px-4">
				<div>
					<dt class="text-muted-foreground">Parts</dt>
					<dd class="font-semibold">{setup.added.length}</dd>
				</div>
				<div>
					<dt class="text-muted-foreground">Reminders</dt>
					<dd class="font-semibold">{setup.ticked}</dd>
				</div>
			</dl>
			<p class="px-4 text-muted-foreground">
				{setup.ticked === 0
					? 'Pick what we should remind you of. You can do so later, too.'
					: 'Intervals count from the last service, or else from all a part has ridden, so some may be due right away. We email you then.'}
			</p>
			<div class="sticky bottom-0 -mx-6 mt-auto flex flex-col gap-3 bg-panel px-6 pt-3 pb-6">
				{#if error !== null}
					<FormError message={error} />
				{/if}
				<div class="flex gap-2">
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the page resolve()s it -->
					<Button href={back.href} onclick={backOnClick(back.href)} variant="tonal">Cancel</Button>
					<Button type="submit" class="flex-1" loading={saving}>
						<CheckIcon aria-hidden="true" />{submit}<Kbd>Ctrl ↵</Kbd>
					</Button>
				</div>
			</div>
		</form>
	</SidePane>
</main>
