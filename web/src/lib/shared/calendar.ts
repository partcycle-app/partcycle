/** Days for a calendar, all as in a date input: "2026-11-02". */

const pad = (n: number, width: number) => String(n).padStart(width, '0');

function dayOf(date: Date): string {
	return `${pad(date.getUTCFullYear(), 4)}-${pad(date.getUTCMonth() + 1, 2)}-${pad(date.getUTCDate(), 2)}`;
}

/** In UTC, so that no change of the clocks gets in the way of counting days. */
function dateOf(day: string): Date {
	return new Date(`${day}T00:00Z`);
}

export function addDays(day: string, days: number): string {
	const date = dateOf(day);
	date.setUTCDate(date.getUTCDate() + days);
	return dayOf(date);
}

/** The same day some months on, or the last of the month where that has fewer days. */
export function addMonths(day: string, months: number): string {
	const date = dateOf(day);
	const wanted = date.getUTCDate();
	date.setUTCDate(1);
	date.setUTCMonth(date.getUTCMonth() + months + 1, 0);
	date.setUTCDate(Math.min(wanted, date.getUTCDate()));
	return dayOf(date);
}

/** Day of the week, 0 = Sunday. */
export function weekday(day: string): number {
	return dateOf(day).getUTCDay();
}

/** The weeks of the month that `day` is in; `null` for days of other months. */
export function weeksOf(day: string, weekStart: number): (string | null)[][] {
	const first = `${day.slice(0, 7)}-01`;
	const before = (weekday(first) - weekStart + 7) % 7;
	const count = Number(addDays(addMonths(first, 1), -1).slice(8));
	return Array.from({ length: Math.ceil((before + count) / 7) }, (_, week) =>
		Array.from({ length: 7 }, (__, i) => {
			const at = week * 7 + i - before;
			return at >= 0 && at < count ? addDays(first, at) : null;
		})
	);
}

/** Day the rider's week starts with, 0 = Sunday; Monday where the browser cannot say. */
export function firstWeekday(language: string): number {
	// Not in every browser yet, whatever the types say.
	const locale: { getWeekInfo?: () => { firstDay: number } } = new Intl.Locale(language);
	return (locale.getWeekInfo?.().firstDay ?? 1) % 7;
}
