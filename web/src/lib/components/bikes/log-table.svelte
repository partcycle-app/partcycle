<!-- The log of a bike on a wide screen: one line per entry, by month. A row selects its entry. -->
<script lang="ts">
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import type { LogLine } from '#lib/parts/log.js';
	import { byMonth } from '#lib/parts/history.js';
	import { cn, inPlace } from '#lib/utils.js';

	let {
		lines,
		href,
		selected,
		hovered,
		onselect,
		onhover
	}: {
		/** Newest first. */
		lines: LogLine[];
		/** The page's own address; a row links to it with its entry. */
		href: string;
		selected: string | null;
		/** Part under the pointer in the drawing. */
		hovered: string | null;
		onselect: (id: string) => void;
		/** Part of the entry under the pointer, `null` when it leaves. */
		onhover: (id: string | null) => void;
	} = $props();

	const cell = 'px-2.5 whitespace-nowrap';
	const head = 'h-touch px-2.5 text-left font-normal text-muted-foreground desktop:h-table-row';
	// Narrow tables drop what the pane says anyway.
	const type = 'hidden @3xl:table-cell';
	const elsewhere = 'hidden @4xl:table-cell';
</script>

<div class="@container">
	<table class="w-full border-separate border-spacing-0">
		<thead>
			<tr>
				<th scope="col" class={head}>Date</th>
				<th scope="col" class={head}>What</th>
				<th scope="col" class={head}>Part</th>
				<th scope="col" class={cn(head, type)}>Type</th>
				<th scope="col" class={cn(head, elsewhere)}>Elsewhere</th>
			</tr>
		</thead>
		{#each byMonth(lines) as month (month.label)}
			<tbody>
				<tr>
					<th scope="rowgroup" colspan={5} class="px-2.5 pt-3 pb-1.5 text-left font-semibold">
						{month.label}
					</th>
				</tr>
				{#each month.entries as line (line.id)}
					{const current = $derived(line.id === selected)}
					{const details = $derived(line.service?.details ?? [])}
					<tr
						data-row={line.id}
						class={cn(
							'relative h-touch hover:bg-card desktop:h-table-row',
							line.part.id === hovered && 'bg-card',
							current && 'bg-selected hover:bg-selected'
						)}
						onmouseenter={() => {
							onhover(line.part.id);
						}}
						onmouseleave={() => {
							onhover(null);
						}}
					>
						<td class={cn(cell, 'rounded-l-md text-muted-foreground')}>{line.date}</td>
						<td class={cn(cell, 'w-1/2 max-w-0 min-w-40', details.length > 0 && 'py-1.5')}>
							<div class="flex items-center gap-2.5">
								<ServiceIcon kind={line.icon} class="size-5" />
								<div class="min-w-0">
									<!-- The link covers the row, so all of it can be clicked. -->
									<!-- eslint-disable svelte/no-navigation-without-resolve -- the page resolve()s it -->
									<a
										href={`${href}?entry=${line.id}`}
										aria-current={current ? 'true' : undefined}
										title={line.text}
										{...inPlace(() => {
											onselect(line.id);
										})}
										class="block truncate font-medium outline-none after:absolute after:inset-0 after:rounded-md after:-outline-offset-2 after:outline-ring focus-visible:after:outline-2"
									>
										{line.text}
									</a>
									{#each details as detail (detail)}
										<span class="block truncate text-caption text-muted-foreground" title={detail}>
											{detail}
										</span>
									{/each}
									<!-- eslint-enable svelte/no-navigation-without-resolve -->
								</div>
							</div>
						</td>
						<td class={cn(cell, 'w-1/2 max-w-0 min-w-32 rounded-r-md @3xl:rounded-none')}>
							<span class="flex items-center gap-3">
								<PartIcon type={line.part.type} class="size-5 flex-none" />
								<span class="truncate">{line.part.name}</span>
							</span>
						</td>
						<td class={cn(cell, type, 'rounded-r-md text-muted-foreground @4xl:rounded-none')}>
							{line.type}
						</td>
						<td class={cn(cell, elsewhere, 'rounded-r-md text-muted-foreground')}>
							<span class="inline-block first-letter:uppercase">{line.elsewhere ?? ''}</span>
						</td>
					</tr>
				{/each}
			</tbody>
		{/each}
	</table>
</div>
