import { tick, untrack } from 'svelte';
import { offline, problemOf } from './api/client.js';

interface Entry {
	id: string;
}

export interface Page<T> {
	items: T[];
	/** Where the next page starts; `null` after the last one. */
	next: string | null;
}

interface Answer<T> {
	data?: { items: T[]; next_cursor?: string | null };
	error?: unknown;
	response: Response;
}

interface Options<T> {
	/** What the list is about, e.g. the bike. Another one starts over. */
	about: () => string;
	/** The first page as the page data has it; `null` if the list has to ask for it itself. */
	first: () => Page<T> | null;
	/** The page data. Once it changes, all that was loaded is brought up to date. */
	source: () => object;
	/** Asks for one page. */
	get: (query: { limit: number; cursor?: string }) => Promise<Answer<T>>;
}

/** What the list loaded itself, the first page included. */
interface Loaded<T> extends Page<T> {
	about: string;
	source: object;
}

const pageSize = 50;
/** The most the API gives at once. */
const maxPageSize = 200;

/**
 * The first page as the server has it now, then the older entries that were
 * loaded before. One that slid out of the first page stays, one that slid
 * into it is not there twice.
 */
export function withOlder<T extends Entry>(first: T[], loaded: T[]): T[] {
	const last = first.at(-1);
	if (last === undefined) {
		return [];
	}
	const at = loaded.findIndex((entry) => entry.id === last.id);
	return at === -1 ? append(first, loaded) : append(first, loaded.slice(at + 1));
}

function append<T extends Entry>(items: T[], more: T[]): T[] {
	const known = new Set(items.map((entry) => entry.id));
	return [...items, ...more.filter((entry) => !known.has(entry.id))];
}

/**
 * A list with "Load more", newest first. The first page comes with the page
 * data, the rest is loaded here. Create it while a component is set up.
 */
export class PagedList<T extends Entry> {
	loading = $state(false);
	failure = $state<string | null>(null);

	readonly #options: Options<T>;
	#loaded = $state.raw<Loaded<T> | null>(null);
	/** Counts what was asked for; only the answer to the last one counts. */
	#asked = 0;
	#work: Promise<void> = Promise.resolve();

	readonly #page: Page<T> = $derived.by(() => {
		const { about, first, source } = this.#options;
		const start = first();
		// What was loaded about something else is never shown, not even for a moment.
		const loaded = this.#loaded?.about === about() ? this.#loaded : null;
		if (start === null) {
			return loaded ?? { items: [], next: null };
		}
		if (loaded === null || start.next === null) {
			return start;
		}
		return loaded.source === source()
			? loaded
			: { items: withOlder(start.items, loaded.items), next: loaded.next };
	});

	constructor(options: Options<T>) {
		this.#options = options;
		let was: { about: string; source: object } | null = null;
		$effect(() => {
			const now = { about: options.about(), source: options.source() };
			const other = was?.about !== now.about;
			const changed = other || was?.source !== now.source;
			was = now;
			if (changed) {
				untrack(() => {
					this.#follow(other);
				});
			}
		});
	}

	get items(): T[] {
		return this.#page.items;
	}

	/** Whether there are older entries to load. */
	get more(): boolean {
		return this.#page.next !== null;
	}

	loadMore(): void {
		const { items, next } = this.#page;
		if (next !== null) {
			this.#work = this.#load({ items, next }, 1);
		}
	}

	/** After a failure: asks again for what is missing. */
	retry(): void {
		this.#reload();
	}

	/** Once the list has caught up with the page data. */
	async settled(): Promise<void> {
		await tick();
		await this.#work;
	}

	#follow(other: boolean): void {
		if (other) {
			// No answer about the former one is awaited any more.
			this.#asked += 1;
			this.#loaded = null;
			this.loading = false;
			this.failure = null;
		}
		if (this.#loaded !== null || this.#options.first() === null) {
			this.#reload();
		}
	}

	/** Loads as many entries as there were. */
	#reload(): void {
		const count = Math.max(this.#loaded?.items.length ?? 0, pageSize);
		const start = this.#options.first();
		this.#work = this.#load(
			start ?? { items: [], next: null },
			count - (start?.items.length ?? 0),
			start === null
		);
	}

	/** Appends pages to `start` until `count` more entries are there. */
	async #load(start: Page<T>, count: number, fromTop = false): Promise<void> {
		const { about, source, get } = this.#options;
		const [aboutNow, sourceNow] = [about(), source()];
		this.#asked += 1;
		const mine = this.#asked;
		const isLate = (): boolean => mine !== this.#asked;
		let { items, next } = start;
		let first = fromTop;
		this.loading = true;
		this.failure = null;
		try {
			const enough = items.length + count;
			while (first || (next !== null && items.length < enough)) {
				const limit = Math.min(Math.max(enough - items.length, pageSize), maxPageSize);
				const result = await get(next === null ? { limit } : { limit, cursor: next });
				if (isLate()) {
					return;
				}
				if (result.data === undefined) {
					const problem = problemOf(result);
					this.failure = problem.detail ?? problem.title;
					return;
				}
				items = append(items, result.data.items);
				next = result.data.next_cursor ?? null;
				first = false;
			}
			this.#loaded = { about: aboutNow, source: sourceNow, items, next };
		} catch {
			if (!isLate()) {
				this.failure = offline.detail ?? offline.title;
			}
		} finally {
			if (!isLate()) {
				this.loading = false;
			}
		}
	}
}
