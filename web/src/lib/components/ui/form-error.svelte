<!-- Why a form or an action failed, read out as soon as it appears. -->
<script lang="ts">
	import { WarningCircleIcon } from 'phosphor-svelte';

	let { message, id }: { message: string; id?: string } = $props();
</script>

<p {id} role="alert" class="flex items-start gap-2 text-small text-destructive">
	<WarningCircleIcon size={16} weight="bold" aria-hidden="true" class="mt-0.5 flex-none" />{message}
</p>
