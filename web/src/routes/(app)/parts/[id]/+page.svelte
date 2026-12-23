<script lang="ts">
	import { resolve } from '$app/paths';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import PartDetail from '#lib/components/bike/part-detail.svelte';
	import { partNote } from '#lib/part.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const part = $derived(data.part);
	const units = $derived(data.user.unit_system);
	const now = new Date();
	const back = $derived(
		data.bike === null
			? { href: resolve('/(app)/parts'), label: 'Parts' }
			: { href: resolve('/(app)/bikes/[id]', { id: data.bike.id }), label: data.bike.name }
	);
</script>

<svelte:head>
	<title>{part.name}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
	<PageHeader title={part.name} {back} note={partNote(part, data.bike, now)} />
	<PartDetail view={data} {units} {now} />
</main>
