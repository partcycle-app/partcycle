import { loadAddPart } from '#lib/mounting.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => ({ add: await loadAddPart(fetch) });
