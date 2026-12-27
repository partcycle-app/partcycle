<!-- A part on its own page, below the title. The wide page is `wide-part.svelte`. -->
<script lang="ts">
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import { PartReminding } from '#lib/parts/part-reminding.svelte.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import PartActions from './part-actions.svelte';
	import PartManage from './part-manage.svelte';
	import PartRecord from './part-record.svelte';
	import PartReminderForm from './part-reminder-form.svelte';
	import PartRules from './part-rules.svelte';

	let { view, units, now }: { view: PartView; units: UnitSystem; now: Date } = $props();

	const reminding = new PartReminding(() => view);
	const heading = $derived(reminding.heading);
</script>

<PartRules {view} {reminding} {units} {now} />
<PartActions {view} />
<PartRecord {view} {units} {now} />
<PartManage id={view.part.id} class="mt-2 grid-flow-col justify-start" />

{#if heading !== null}
	<Sheet
		title={heading.title}
		subtitle={heading.subtitle}
		label={`${heading.title}: ${heading.subtitle}`}
		onclose={() => {
			reminding.close();
		}}
	>
		{#snippet icon()}<PartIcon type={view.part.type} class="size-7" />{/snippet}
		<PartReminderForm {view} {reminding} {units} {now} />
	</Sheet>
{/if}
