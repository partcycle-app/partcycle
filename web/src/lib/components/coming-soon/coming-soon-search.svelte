<!-- A search field in the look of `PartSearch` that takes no text yet. -->
<script lang="ts">
	import { MagnifyingGlassIcon } from 'phosphor-svelte';
	import ComingSoonBadge from './coming-soon-badge.svelte';

	let { label }: { label: string } = $props();
</script>

<label
	class="flex h-touch w-full items-center gap-2.5 rounded-full bg-card pr-2.5 pl-4 text-muted-foreground desktop:h-dense"
>
	<MagnifyingGlassIcon size={18} aria-hidden="true" class="flex-none" />
	<input
		type="text"
		disabled
		aria-label={label}
		placeholder={label}
		class="min-w-0 flex-1 bg-transparent placeholder:text-muted-foreground"
	/>
	<ComingSoonBadge />
</label>
