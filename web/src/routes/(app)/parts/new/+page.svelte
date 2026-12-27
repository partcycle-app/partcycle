<!--
  Add a part: its kind first, then the details. A spot on a bike links here
  with the kind and the spot, so neither is asked again.
-->
<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import AddPartForm from '#lib/components/parts/add-part-form.svelte';
	import KindList from '#lib/components/parts/kind-list.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import { showDone } from '#lib/components/service/done.js';
	import { findKind, mountPlaces, placeKey } from '#lib/parts/mounting.js';
	import type { ReminderHeader } from '#lib/service/reminder.js';
	import type { Done } from '#lib/shared/undo.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const query = $derived(page.url.searchParams);
	const kind = $derived(findKind(query.get('type'), query.get('subtype')));
	const place = $derived.by(() => {
		const parent = query.get('parent');
		const slot = query.get('slot');
		if (kind === null || parent === null || slot === null) {
			return null;
		}
		const { bikes, parts, types } = data.add;
		const key = placeKey(parent, slot);
		return mountPlaces(kind.type, bikes, parts, types).find((p) => p.key === key) ?? null;
	});
	const title = $derived(kind === null ? 'Add part' : `Add ${kind.label.toLowerCase()}`);

	let cameFromApp = $state(false);
	afterNavigate(({ from, to }) => {
		// Not when only the reminder opens or closes.
		if (from !== null && from.url.href !== to?.url.href) {
			cameFromApp = true;
		}
	});

	/** Set here, as after a reload the form is empty and its reminder is gone. */
	let opened = $state(false);
	const reminding = $derived(opened && page.state.reminder === true);

	/** An entry in the history of its own, so the browser's way back leads to the form. */
	function showReminder(show: boolean): void {
		if (show) {
			opened = true;
			// eslint-disable-next-line svelte/no-navigation-without-resolve -- stays on this page
			void goto(page.url.href, { shallow: true, state: { reminder: true } });
		} else {
			history.back();
		}
	}

	async function done(result: Done, bikeId: string | null): Promise<void> {
		showDone(result);
		if (place !== null && cameFromApp) {
			// The bike, where the spot was picked.
			history.back();
			return;
		}
		await goto(
			bikeId !== null ? resolve('/(app)/bikes/[id]', { id: bikeId }) : resolve('/(app)/parts'),
			{ replace: true }
		);
	}
</script>

<svelte:head>
	<title>{title}</title>
</svelte:head>

<main class="mx-auto flex w-full max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
	{#if !reminding}
		<PageHeader
			{title}
			note={place?.label ?? ''}
			back={place !== null
				? { href: resolve('/(app)/bikes/[id]', { id: place.bike.id }), label: place.bike.name }
				: kind !== null
					? { href: resolve('/(app)/parts/new'), label: 'the kinds' }
					: { href: resolve('/(app)/parts'), label: 'Parts' }}
		/>
	{/if}
	{#if kind === null}
		<KindList catalog={data.add.catalog} />
	{:else}
		{#key `${kind.label}:${place?.key ?? ''}`}
			<AddPartForm
				data={data.add}
				{kind}
				{place}
				fresh={query.has('fresh')}
				model={query.get('model') ?? ''}
				units={data.user.unit_system}
				bind:reminding={() => reminding, showReminder}
				ondone={(result: Done, bikeId: string | null) => void done(result, bikeId)}
			>
				{#snippet subheader({ title: heading, note, back }: ReminderHeader)}
					<PageHeader title={heading} {note} back={{ label: title, onclick: back }} />
				{/snippet}
			</AddPartForm>
		{/key}
	{/if}
</main>
