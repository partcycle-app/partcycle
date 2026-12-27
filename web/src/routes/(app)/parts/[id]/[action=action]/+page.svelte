<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import ActionForm from '#lib/components/parts/action-form.svelte';
	import { showDone } from '#lib/components/service/done.js';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import { actionHeading } from '#lib/parts/part-action.js';
	import type { Done } from '#lib/shared/undo.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const subject = $derived(data.subject);
	const units = $derived(data.user.unit_system);
	const heading = $derived(actionHeading(data, units, new Date()));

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

	async function done(result: Done): Promise<void> {
		showDone(result);
		if (result.gone === true) {
			// Not back: the part's own page is gone, too.
			await goto(
				data.bike === null
					? resolve('/(app)/parts')
					: resolve('/(app)/bikes/[id]', { id: data.bike.id }),
				{ replace: true }
			);
			return;
		}
		await close();
	}
</script>

<svelte:head>
	<title>{heading.label}</title>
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

<Sheet title={heading.title} subtitle={heading.subtitle} label={heading.label} onclose={close}>
	{#snippet icon()}<PartIcon type={subject.type} class="size-7" />{/snippet}
	<ActionForm {data} {units} ondone={(result: Done) => void done(result)} />
</Sheet>
