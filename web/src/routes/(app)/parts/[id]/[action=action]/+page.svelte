<script lang="ts">
	import { resolve } from '$app/paths';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import ActionForm from '#lib/components/parts/action-form.svelte';
	import ChainQuestion from '#lib/components/service/chain-question.svelte';
	import { showDone } from '#lib/components/service/done.js';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import { actionHeading } from '#lib/parts/part-forms.js';
	import { askText, askTitle, type Logged } from '#lib/service/chain-condition.js';
	import { goBack } from '#lib/shared/way-back.js';
	import type { Done } from '#lib/shared/undo.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const form = $derived(data.form);
	const { subject, bike } = $derived(form);
	const units = $derived(data.user.unit_system);
	const heading = $derived(actionHeading(form, units, new Date()));

	const partPage = $derived(resolve('/(app)/parts/[id]', { id: subject.id }));

	// Back to the screen it was opened from, so the bike page or the garage stays
	// where it was. Opened directly: the part.
	const close = (): Promise<void> =>
		goBack(subject.isBike ? resolve('/(app)/bikes/[id]', { id: subject.id }) : partPage);

	/** Logged, but there is a question left. */
	let asked = $state.raw<Logged | null>(null);

	function formDone(result: Logged): void {
		if (result.question === undefined) {
			void done(result);
		} else {
			asked = result;
		}
	}

	async function done(result: Done): Promise<void> {
		showDone(result);
		if (result.gone === true) {
			// The part's own page is gone, too.
			await goBack(
				bike === null ? resolve('/(app)/parts') : resolve('/(app)/bikes/[id]', { id: bike.id }),
				partPage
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
		{bike?.name ?? subject.name}
	</p>
	{#if bike !== null}
		<div class="mx-auto w-full max-w-67.5">
			<BikeDrawing drawing={bike.type} parts={form.drawn} />
		</div>
	{/if}
</div>

<Sheet
	title={asked === null ? heading.title : askTitle}
	subtitle={asked === null ? heading.subtitle : askText}
	label={heading.label}
	onclose={close}
>
	{#snippet icon()}<PartIcon type={subject.type} class="size-7" />{/snippet}
	{#if asked?.question !== undefined}
		<ChainQuestion
			question={asked.question}
			done={asked}
			{units}
			ondone={(result: Done) => void done(result)}
		/>
	{:else}
		<ActionForm data={form} {units} ondone={formDone} />
	{/if}
</Sheet>
