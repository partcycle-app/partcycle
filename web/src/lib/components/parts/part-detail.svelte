<!-- A part on its own page, below the title. The wide page is `wide-part.svelte`. -->
<script lang="ts">
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import PartActions from './part-actions.svelte';
	import PartManage from './part-manage.svelte';
	import PartRecord from './part-record.svelte';
	import PartIntervalForm from './part-interval-form.svelte';
	import PartRules from './part-rules.svelte';

	let { view, units, now }: { view: PartView; units: UnitSystem; now: Date } = $props();

	const interval = new PartInterval(() => view);
	const heading = $derived(interval.heading);
</script>

<PartRules {view} {interval} {units} {now} />
<PartActions {view} />
<PartRecord {view} {units} {now} />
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
