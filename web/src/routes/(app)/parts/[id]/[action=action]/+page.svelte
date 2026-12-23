<script lang="ts">
	import { afterNavigate, goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { partLabel } from '#lib/bike.js';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Sheet from '#lib/components/sheet/sheet.svelte';
	import ServiceSheet from '#lib/components/sheet/service-sheet.svelte';
	import SwapSheet from '#lib/components/sheet/swap-sheet.svelte';
	import UnmountSheet from '#lib/components/sheet/unmount-sheet.svelte';
	import { formatDistance } from '#lib/format.js';
	import { ruleAction, ruleDetail, statusOf } from '#lib/garage.js';
	import type { Done } from '#lib/service.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const subject = $derived(data.subject);
	const units = $derived(data.user.unit_system);
	const mounted = $derived(subject.mount !== null);

	const labels = { service: 'Log service for', swap: 'Swap', unmount: 'Unmount' } as const;
	const label = $derived(`${labels[data.action]} ${subject.name}`);

	// What it is about on one line: the most urgent rule, else the distance.
	const urgent = $derived(
		data.rules
			.filter((rule) => statusOf(rule) !== 'ok')
			.sort((a, b) => b.status.progress - a.status.progress)[0]
	);
	const distance = $derived(formatDistance(subject.usage.distance, units));
	const heading = $derived.by(() => {
		const place = partLabel(subject.type, subject.mount?.slot ?? null).toLowerCase();
		const left = urgent === undefined ? null : ruleDetail(urgent, units, new Date());
		switch (data.action) {
			case 'service':
				return {
					title: subject.name,
					subtitle:
						urgent === undefined
							? `${distance} ridden`
							: `${ruleAction(urgent.kind)}: ${left ?? ''}`
				};
			case 'swap':
				return {
					title: `Swap ${place}`,
					subtitle: `${subject.name}, ${left ?? `${distance} ridden`}`
				};
			case 'unmount':
				return {
					title: `Unmount ${place}`,
					subtitle: `${subject.name}, ${distance} ridden`
				};
		}
	});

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
	<title>{label}</title>
</svelte:head>

<!-- What the sheet opens over, for orientation. -->
<div aria-hidden="true" class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7">
	<p class="flex min-h-16 items-center text-heading font-semibold tracking-tight">
		{data.bike?.name ?? subject.name}
	</p>
	{#if data.bike !== null}
		<div class="mx-auto w-full max-w-67.5">
			<BikeDrawing drawing={data.bike.type} parts={data.drawn} />
		</div>
	{/if}
</div>

<Sheet title={heading.title} subtitle={heading.subtitle} {label} onclose={close}>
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
		<SwapSheet subject={{ ...subject, mounted }} stock={data.stock} {units} ondone={done} />
	{:else}
		<UnmountSheet
			{subject}
			bikeName={data.bike?.name ?? null}
			children={data.children}
			ondone={done}
		/>
	{/if}
</Sheet>
