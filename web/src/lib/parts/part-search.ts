import { createContext } from 'svelte';

/**
 * What the header of the wide bike page shares with the table: the header
 * belongs to the layout, the table to the page.
 */
export const [getPartSearch, setPartSearch] = createContext<{
	/** What the search field holds. */
	query: string;
	/** Opens the form for a new part beside the table, `null` without a table. */
	add: (() => void) | null;
}>();
