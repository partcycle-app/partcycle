<!-- Whose interval it is, as an icon before "Every 400 km". -->
<script lang="ts">
	import { sourceLabels, type IntervalSource } from '#lib/service/rule-card.js';
	import { sourceIcons } from '#lib/service/source-icons.js';

	let { source }: { source: IntervalSource } = $props();

	const Icon = $derived(sourceIcons[source]);
	const label = $derived(sourceLabels[source]);
</script>

<span role="img" aria-label={label} title={label} class="mr-1 inline-block align-[-3px]">
	<Icon size={16} weight="bold" aria-hidden="true" />
</span>
