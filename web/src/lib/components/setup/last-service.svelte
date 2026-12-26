<!-- The day a service was last done, for a reminder in the setup of a bike. -->
<script lang="ts">
	import FormError from '#lib/components/app/form-error.svelte';
	import { toDayInput } from '#lib/day.js';
	import { lastServiceProblem, type SetupRule } from '#lib/setup.js';

	/** `rule` is the page's own state: typing changes it. */
	let { rule = $bindable(), hintId }: { rule: SetupRule; hintId: string } = $props();

	const now = new Date();
	const today = toDayInput(now);
	const wrong = $derived(lastServiceProblem(rule, now));
</script>

<label
	class="flex min-h-touch items-center gap-4 rounded-md bg-raised px-4 -outline-offset-2 outline-ring focus-within:outline-2"
>
	<span class="font-medium">Last service</span>
	<input
		type="date"
		max={today}
		bind:value={rule.lastService}
		aria-invalid={wrong === null ? undefined : true}
		aria-describedby={hintId}
		class="ml-auto self-stretch bg-transparent font-semibold outline-none"
	/>
</label>
{#if wrong !== null}
	<FormError id={hintId} message={wrong} />
{:else}
	<p id={hintId} class="text-small text-muted-foreground">
		The reminder counts from that day. Leave it empty if you don’t know: then all the part has
		ridden counts.
	</p>
{/if}
