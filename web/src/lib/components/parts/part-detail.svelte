<!-- A part on its own page, below the title. The wide page is `wide-part.svelte`. -->
<script lang="ts">
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import type { PartPage } from '#lib/parts/part-page.js';
	import { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { wearCurve } from '#lib/parts/wear-curve.js';
	import { actionLinks } from './action-link.js';
	import PartActions from './part-actions.svelte';
	import PartManage from './part-manage.svelte';
	import PartRecord from './part-record.svelte';
	import PartIntervalForm from './part-interval-form.svelte';
	import PartRules from './part-rules.svelte';
	import PhoneCurve from './phone-curve.svelte';

	let { view, units, now }: { view: PartPage; units: UnitSystem; now: Date } = $props();

	/** The service of the history being corrected. */
	let correcting = $state.raw<LoggedService | null>(null);

	const interval = new PartInterval(() => view);
	const curve = $derived(wearCurve(view, view.life, units));
	const link = $derived(actionLinks(view.part.id, undefined));
	const heading = $derived(interval.heading);
</script>

<PartRules {view} {interval} {units} {now} />
<PartActions {view} />
{#if curve !== null}
	<PhoneCurve {curve} {units} href={link('service', 'measure').href} />
{/if}
<PartRecord
	{view}
	{units}
	{now}
	oncorrect={(service: LoggedService) => {
		correcting = service;
	}}
/>
<PartManage id={view.part.id} class="mt-2 grid-flow-col justify-start" />

{#if heading !== null}
	<Sheet
		title={heading.title}
		subtitle={heading.subtitle}
		label={`${heading.title}: ${heading.subtitle}`}
		onclose={() => {
			interval.close();
		}}
	>
		{#snippet icon()}<PartIcon type={view.part.type} class="size-7" />{/snippet}
		<PartIntervalForm {view} {interval} {units} {now} />
	</Sheet>
{/if}

{#if correcting !== null}
	<EditServiceSheet
		service={correcting}
		partName={view.part.name}
		onclose={() => (correcting = null)}
	/>
{/if}
