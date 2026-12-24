<!--
  Add a part: its kind first, then the details. A spot on a bike links here
  with the kind and the spot, so neither is asked again.
-->
<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import AddPartForm from '#lib/components/add-part/add-part-form.svelte';
	import KindList from '#lib/components/add-part/kind-list.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { showDone } from '#lib/components/sheet/done.js';
	import { findKind, mountPlaces, placeKey } from '#lib/mounting.js';
	import type { Done } from '#lib/service.js';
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
	afterNavigate(({ from }) => {
		cameFromApp = from !== null;
	});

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
	<PageHeader
		{title}
		note={place?.label ?? ''}
		back={place !== null
			? { href: resolve('/(app)/bikes/[id]', { id: place.bike.id }), label: place.bike.name }
			: kind !== null
				? { href: resolve('/(app)/parts/new'), label: 'the kinds' }
				: { href: resolve('/(app)/parts'), label: 'Parts' }}
	/>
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
				ondone={(result: Done, bikeId: string | null) => void done(result, bikeId)}
			/>
		{/key}
	{/if}
</main>
