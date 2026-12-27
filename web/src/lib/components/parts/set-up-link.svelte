<!-- Opens the form for a reminder of a part that has none, in its sheet or, as a button, in place. -->
<script lang="ts">
	import { PlusIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { actionLinks } from './action-link.js';

	let {
		id,
		kind = null,
		label,
		text = 'Set up',
		onopen,
		class: className
	}: {
		/** The part. */
		id: string;
		/** The service to start with. */
		kind?: string | null;
		/** What it does, for screen readers: "Set up reminder for Chain B". */
		label: string;
		text?: string;
		/** Opens the form in place instead of its sheet. */
		onopen?: (() => void) | undefined;
		class?: string;
	} = $props();

	const target = $derived(
		onopen === undefined ? actionLinks(id, undefined)('remind', kind) : { onclick: onopen }
	);
</script>

<Button {...target} variant="ghost" aria-label={label} class={className}>
	<PlusIcon weight="bold" aria-hidden="true" />{text}
</Button>
