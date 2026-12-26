/** Whether a table with its pane fits (80rem, as `xl:`): there, a page of one thing opens in it. */
export function isWide(): boolean {
	return matchMedia('(min-width: 80rem)').matches;
}
