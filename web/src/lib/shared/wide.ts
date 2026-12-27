import { MediaQuery } from 'svelte/reactivity';

/** A table with its pane fits (`xl:`); there, a page of one thing opens in it. */
export const wide = new MediaQuery('min-width: 80rem');

/** The side menu fits next to the page (`lg:`). */
export const besideMenu = new MediaQuery('min-width: 64rem');
