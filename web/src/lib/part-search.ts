import { createContext } from 'svelte';

/**
 * What the search field in the header of the wide bike page holds. The header
 * belongs to the layout, the table it filters to the page.
 */
export const [getPartSearch, setPartSearch] = createContext<{ query: string }>();
