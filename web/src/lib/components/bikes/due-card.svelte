<!-- The most urgent job of a page, first in its list. One per page. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { TaskAction } from '#lib/service/status.js';
	import { onPlainClick } from '#lib/utils.js';

	let {
		id,
		type,
		title,
		why,
		action,
		onopen
	}: {
		/** The part, or the bike for rules on the bike itself. */
		id: string;
		type: components['schemas']['ComponentType'];
		/** "Wax Chain B" */
		title: string;
		/** "Grinder, 10 km over" */
		why: string;
		action: TaskAction;
		/** Opens the form in place instead of its sheet. */
		onopen?: () => void;
	} = $props();

	const href = $derived.by(() => {
		const query = [
			...(action.kind === null ? [] : [`kind=${action.kind}`]),
			...(type === 'bike' ? ['bike'] : [])
		].join('&');
		const path = resolve('/(app)/parts/[id]/[action=action]', { id, action: action.sheet });
		return query === '' ? path : `${path}?${query}`;
	});
</script>

<div
	class="flex min-h-22 items-center gap-3.5 bg-status-due-bg! px-4 py-3.5 text-status-due desktop:min-h-18"
>
	<PartIcon {type} class="size-7" />
	<div class="min-w-0 flex-1">
		<p
			class="line-clamp-2 text-card-title leading-tight font-semibold wrap-anywhere desktop:text-lead"
		>
			{title}
		</p>
		<p class="text-small text-status-due-muted">{why}</p>
	</div>
	<Button
		{href}
		onclick={onopen && onPlainClick(onopen)}
		variant="due"
		aria-label={`${action.label}: ${title}`}
	>
		{action.label}
	</Button>
</div>
