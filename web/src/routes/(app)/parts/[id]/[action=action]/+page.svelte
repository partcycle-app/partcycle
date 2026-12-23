<script lang="ts">
	import { afterNavigate, goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Sheet from '#lib/components/sheet/sheet.svelte';
	import ServiceSheet from '#lib/components/sheet/service-sheet.svelte';
	import SwapSheet from '#lib/components/sheet/swap-sheet.svelte';
	import UnmountSheet from '#lib/components/sheet/unmount-sheet.svelte';
	import type { Done } from '#lib/service.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const subject = $derived(data.subject);
	const units = $derived(data.user.unit_system);
	const mounted = $derived(subject.mount !== null);

	const titles = { service: 'Log service', swap: 'Swap', unmount: 'Unmount' } as const;
	const labels = { service: 'Log service for', swap: 'Swap', unmount: 'Unmount' } as const;
	const title = $derived(titles[data.action]);

	// Came here from another screen of the app: closing goes back there, so the
	// bike page or the garage stays where it was. Opened directly: the part.
	let cameFromApp = $state(false);
	afterNavigate(({ from }) => {
		cameFromApp = from !== null;
	});

	async function close(): Promise<void> {
		if (cameFromApp) {
			history.back();
			return;
		}
		await goto(
			subject.isBike
				? resolve('/(app)/bikes/[id]', { id: subject.id })
				: resolve('/(app)/parts/[id]', { id: subject.id }),
			{ replace: true }
		);
	}

	async function done({ message, undo }: Done): Promise<void> {
		showToast(
			message,
			undo === undefined
				? undefined
				: {
						label: 'Undo',
						run: async () => {
							await undo();
							await refreshAll();
						}
					}
		);
		await close();
	}
</script>

<svelte:head>
	<title>{title}: {subject.name}</title>
</svelte:head>

<!-- What the sheet opens over, for orientation. -->
<div
	aria-hidden="true"
	class="mx-auto max-w-3xl px-5 pt-11 text-heading font-heading tracking-tight"
>
	{subject.name}
</div>

<Sheet
	{title}
	subtitle={subject.name}
	label={`${labels[data.action]} ${subject.name}`}
	onclose={close}
>
	{#snippet icon()}<PartIcon type={subject.type} class="size-7" />{/snippet}
	{#if data.action === 'service'}
		<ServiceSheet
			subject={{ ...subject, mounted }}
			componentType={data.componentType}
			rules={data.rules}
			stock={data.stock}
			requested={data.kind}
			{units}
			ondone={done}
		/>
	{:else if data.action === 'swap'}
		<SwapSheet
			subject={{ ...subject, mounted }}
			bikeName={data.bike?.name ?? null}
			rules={data.rules}
			stock={data.stock}
			{units}
			ondone={done}
		/>
	{:else}
		<UnmountSheet
			{subject}
			bikeName={data.bike?.name ?? null}
			children={data.children}
			{units}
			ondone={done}
		/>
	{/if}
</Sheet>
