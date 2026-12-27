<!--
  A month to pick a day from. Its title switches to the months of a year, so
  that a day years ago is a few taps away. Keys: arrows, Home and End for the
  week, Page Up and Page Down for the month (with Shift: the year).
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { CaretDownIcon, CaretLeftIcon, CaretRightIcon } from 'phosphor-svelte';
	import { addDays, addMonths, firstWeekday, weekday, weeksOf } from '#lib/shared/calendar.js';
	import { startOfDay, toDayInput } from '#lib/shared/day.js';
	import { formatLongMonthYear } from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import { Button } from '#lib/components/ui/button/index.js';

	let {
		value = $bindable(),
		min = '',
		max,
		label
	}: {
		/** As in a date input, empty for none. */
		value: string;
		/** The first day to pick, if there is one. */
		min?: string;
		/** The last day to pick. */
		max: string;
		/** What the day is, e.g. "Mounted on". */
		label: string;
	} = $props();

	/** The day that has the keyboard, and with it the month on show. */
	let cursor = $state('');
	const at = $derived(cursor || value || max);
	let view = $state<'days' | 'months'>('days');
	let grid = $state<HTMLElement>();

	const today = toDayInput(new Date());
	const start = firstWeekday(navigator.language);
	const weeks = $derived(weeksOf(at, start));
	const year = $derived(at.slice(0, 4));
	const months = Array.from({ length: 12 }, (_, i) => String(i + 1).padStart(2, '0'));

	const shortDay = new Intl.DateTimeFormat('en-US', { weekday: 'short' });
	const longDay = new Intl.DateTimeFormat('en-US', { dateStyle: 'full' });
	const shortMonth = new Intl.DateTimeFormat('en-US', { month: 'short' });

	/** To a day, but never past the first or last one. */
	function show(day: string): void {
		cursor = day > max ? max : day < min ? min : day;
	}

	function turn(by: 1 | -1): void {
		show(addMonths(at, view === 'days' ? by : by * 12));
	}

	const canGoOn = $derived(
		view === 'days' ? at.slice(0, 7) < max.slice(0, 7) : year < max.slice(0, 4)
	);

	const canGoBack = $derived(
		view === 'days' ? at.slice(0, 7) > min.slice(0, 7) : year > min.slice(0, 4)
	);

	function target(event: KeyboardEvent): string | null {
		const inWeek = (weekday(at) - start + 7) % 7;
		switch (event.key) {
			case 'ArrowLeft':
				return addDays(at, -1);
			case 'ArrowRight':
				return addDays(at, 1);
			case 'ArrowUp':
				return addDays(at, -7);
			case 'ArrowDown':
				return addDays(at, 7);
			case 'Home':
				return addDays(at, -inWeek);
			case 'End':
				return addDays(at, 6 - inWeek);
			case 'PageUp':
				return addMonths(at, event.shiftKey ? -12 : -1);
			case 'PageDown':
				return addMonths(at, event.shiftKey ? 12 : 1);
			default:
				return null;
		}
	}

	async function onkeydown(event: KeyboardEvent): Promise<void> {
		const day = target(event);
		if (day === null) {
			return;
		}
		event.preventDefault();
		show(day);
		await focusDay();
	}

	async function focusDay(): Promise<void> {
		await tick();
		grid?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
	}

	const cell =
		'inline-flex items-center justify-center rounded-full disabled:opacity-35 desktop:text-small';
	const picked = 'bg-foreground font-semibold text-background';
</script>

<div role="group" aria-label={label} class="flex flex-col gap-1">
	<div class="flex items-center">
		<Button
			variant="ghost"
			class="-ml-1 px-3 font-semibold"
			aria-label={view === 'days'
				? `${formatLongMonthYear(startOfDay(at))}. Pick a month`
				: `${year}. Back to the days`}
			onclick={() => (view = view === 'days' ? 'months' : 'days')}
		>
			<span aria-live="polite">
				{view === 'days' ? formatLongMonthYear(startOfDay(at)) : year}
			</span>
			<CaretDownIcon
				aria-hidden="true"
				weight="bold"
				class={cn('size-3.5', view === 'months' && 'rotate-180')}
			/>
		</Button>
		<span class="flex-1"></span>
		<Button
			variant="ghost"
			size="icon"
			aria-label={view === 'days' ? 'Month before' : 'Year before'}
			disabled={!canGoBack}
			onclick={() => {
				turn(-1);
			}}
		>
			<CaretLeftIcon aria-hidden="true" class="size-4.5" />
		</Button>
		<Button
			variant="ghost"
			size="icon"
			aria-label={view === 'days' ? 'Next month' : 'Next year'}
			disabled={!canGoOn}
			onclick={() => {
				turn(1);
			}}
		>
			<CaretRightIcon aria-hidden="true" class="size-4.5" />
		</Button>
	</div>

	{#if view === 'days'}
		<table class="w-full table-fixed border-collapse text-center">
			<thead>
				<tr>
					{#each weeksOf('2026-11-01', start)[1] ?? [] as day (day)}
						<th scope="col" class="h-7 p-0 text-caption font-normal text-muted-foreground">
							{shortDay.format(startOfDay(day ?? '')).slice(0, 2)}
						</th>
					{/each}
				</tr>
			</thead>
			<tbody bind:this={grid}>
				{#each weeks as week, i (i)}
					<tr>
						{#each week as day, n (n)}
							<td class="p-0">
								{#if day !== null}
									<button
										type="button"
										tabindex={day === at ? 0 : -1}
										aria-label={longDay.format(startOfDay(day))}
										aria-pressed={day === value}
										aria-current={day === today ? 'date' : undefined}
										disabled={day > max || day < min}
										onkeydown={(event: KeyboardEvent) => void onkeydown(event)}
										onclick={() => {
											value = day;
											cursor = day;
										}}
										class={cn(
											cell,
											'size-touch desktop:size-9',
											day === value ? picked : 'enabled:hover:bg-raised',
											day === today && day !== value && 'border border-muted-foreground'
										)}
									>
										{Number(day.slice(8))}
									</button>
								{/if}
							</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		</table>
	{:else}
		<div class="grid grid-cols-4 gap-1 py-1">
			{#each months as month (month)}
				{const first = $derived(`${year}-${month}-01`)}
				{const current = $derived(value.slice(0, 7) === first.slice(0, 7))}
				<button
					type="button"
					aria-label={formatLongMonthYear(startOfDay(first))}
					aria-pressed={current}
					disabled={first > max || first.slice(0, 7) < min.slice(0, 7)}
					onclick={() => {
						show(current ? value : first);
						view = 'days';
						void focusDay();
					}}
					class={cn(cell, 'min-h-touch', current ? picked : 'enabled:hover:bg-raised')}
				>
					{shortMonth.format(startOfDay(first))}
				</button>
			{/each}
		</div>
	{/if}
</div>
