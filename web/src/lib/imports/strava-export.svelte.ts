import { ask, askToRemove } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import type { BikeType } from '#lib/bikes/bike-type.js';
import { formatBytes } from '#lib/shared/format.js';
import { defaultChoices, mapping, mappings, upload, type Choice } from './import.js';
import { readExport } from './read-export.js';

type Bike = components['schemas']['Bike'];
type StravaImport = components['schemas']['StravaImport'];
type StravaImportResult = components['schemas']['StravaImportResult'];

/**
 * The bulk export from Strava, once for the history: read in the browser, then
 * its bikes are matched and the rides imported. The server keeps what was
 * read, so the rider can leave and come back. If the browser cannot read it,
 * the ZIP is uploaded and the server does it in the background.
 */
export class StravaExport {
	/** The import on this page, `current` once it is loaded. */
	id = $state<string | null>(null);
	current = $state<StravaImport | null>(null);
	/** Asking for `current` failed; the next try follows. */
	stalled = $state(false);
	/** Files read on this device of those to read; `null` when it is not reading. */
	reading = $state<{ done: number; total: number } | null>(null);
	/** Share of the ZIP's upload, 0 to 1; `null` without one. */
	uploaded = $state<number | null>(null);
	error = $state<string | null>(null);
	/** Where the rides of each bike go, by its key in the export. */
	choices = $state<Record<string, Choice>>({});
	/** Types of the new bikes, by the same keys. */
	types = $state<Record<string, BikeType | undefined>>({});
	withoutGear = $state<Choice | undefined>('unassigned');
	applying = $state(false);
	/** What the import brought. */
	applied = $state<StravaImportResult | null>(null);
	#checks = $state(0);

	/** Being read, here or on the server, or uploading. */
	readonly busy = $derived(
		this.reading !== null || this.uploaded !== null || this.current?.status === 'processing'
	);
	/** Nothing on its way or waiting for a decision, so another one can come. */
	readonly free = $derived(this.id === null && this.reading === null && this.uploaded === null);

	readonly #bikes: () => Bike[];
	readonly #maxBytes: number | null;
	/** "1 GB", `null` if not known. */
	readonly #maxSize: string | null;

	constructor(bikes: () => Bike[], maxBytes: number | null) {
		this.#bikes = bikes;
		this.#maxBytes = maxBytes;
		this.#maxSize = maxBytes === null ? null : formatBytes(maxBytes);
	}

	/** Goes on with an import from before. */
	resume(id: string): void {
		this.id = id;
		void this.#refresh(id);
	}

	/** Asks again until the export is read, slower while the server does not answer. For an effect. */
	poll(): (() => void) | undefined {
		const { id, current } = this;
		if (
			this.#checks === 0 ||
			id === null ||
			(current !== null && current.status !== 'processing')
		) {
			return undefined;
		}
		const timer = setTimeout(() => void this.#refresh(id), this.stalled ? 5000 : 1500);
		return () => {
			clearTimeout(timer);
		};
	}

	/** Reads the export here, or has the server read it if that does not work. */
	async add(file: File): Promise<void> {
		if (!this.free) {
			this.error = this.#refusal('import_running');
			return;
		}
		this.error = null;
		this.applied = null;
		this.reading = { done: 0, total: 0 };
		const read = await readExport(file, (done, total) => {
			this.reading = { done, total };
		});
		if (read !== null && 'json' in read) {
			// Small next to reading it, so without a bar of its own.
			this.#created(await upload('/v1/strava-imports/parsed', read.json, () => undefined));
		}
		this.reading = null;
		if (read === null) {
			await this.#uploadZip(file);
		} else if ('message' in read) {
			this.error = read.message;
		}
	}

	async #uploadZip(file: File): Promise<void> {
		// Known before the upload, which can take long.
		if (this.#maxBytes !== null && file.size > this.#maxBytes) {
			this.error = this.#refusal('payload_too_large');
			return;
		}
		const form = new FormData();
		form.append('file', file);
		this.uploaded = 0;
		const result = await upload('/v1/strava-imports', form, (share) => {
			this.uploaded = share;
		});
		this.uploaded = null;
		this.#created(result);
	}

	/** Goes on with a new import, or says why there is none. */
	#created(result: Awaited<ReturnType<typeof upload>>): void {
		if ('problem' in result) {
			const { code, detail, title } = result.problem;
			this.error = this.#refusal(code ?? '') ?? detail ?? title;
			return;
		}
		const created = result.data as StravaImport;
		this.id = created.id;
		this.#show(created);
		this.#checks += 1;
	}

	/** Imports the rides as matched. Resolves with whether it worked. */
	async apply(): Promise<boolean> {
		const { current } = this;
		if (current?.summary === null || current?.summary === undefined) {
			return false;
		}
		this.applying = true;
		this.error = null;
		const answer = await ask(
			api.POST('/v1/strava-imports/{id}/apply', {
				params: { path: { id: current.id } },
				body: {
					bikes: mappings(current.summary, this.choices, this.types),
					without_gear: mapping('', this.withoutGear ?? 'unassigned').bike_id ?? null
				}
			})
		);
		this.applying = false;
		if (!answer.ok) {
			this.error = answer.message;
			return false;
		}
		this.#forget();
		this.applied = answer.data;
		return true;
	}

	async discard(): Promise<void> {
		const { current } = this;
		if (current === null) {
			return;
		}
		this.error = null;
		const answer = await askToRemove(
			api.DELETE('/v1/strava-imports/{id}', { params: { path: { id: current.id } } })
		);
		if (answer.ok) {
			this.#forget();
		} else {
			this.error = answer.message;
		}
	}

	async #refresh(id: string): Promise<void> {
		try {
			const result = await api.GET('/v1/strava-imports/{id}', { params: { path: { id } } });
			if (this.id !== id) {
				return;
			}
			if (result.data === undefined) {
				if (result.response.status === 404) {
					// Applied, discarded or expired meanwhile.
					this.#forget();
				} else {
					this.stalled = true;
				}
				return;
			}
			this.stalled = false;
			this.#show(result.data);
		} catch {
			this.stalled = this.id === id;
		} finally {
			this.#checks += 1;
		}
	}

	/** Shows the import, with a first guess for its bikes once it is read. */
	#show(next: StravaImport): void {
		const was = this.current?.status;
		this.current = next;
		if (next.status === 'ready' && was !== 'ready' && next.summary) {
			const usual = this.#bikes().find((b) => b.is_default && b.retired_at === null);
			this.choices = defaultChoices(next.summary, this.#bikes());
			this.types = {};
			this.withoutGear = usual === undefined ? 'unassigned' : `bike:${usual.id}`;
		}
	}

	#forget(): void {
		this.id = null;
		this.current = null;
		this.stalled = false;
	}

	/** Why an upload is refused, `null` for a code without a text here. */
	#refusal(code: string): string | null {
		switch (code) {
			case 'import_running':
				return 'An export is still being uploaded or read. Wait for it to finish.';
			case 'payload_too_large':
				return `The ZIP is ${this.#maxSize === null ? 'too large' : `over ${this.#maxSize}`}. Delete the “media” folder from it and try again: it holds your photos and videos, and we don’t need them.`;
			case 'import_storage_full':
				return 'There is no room for another export right now. Try again in a few minutes.';
			default:
				return null;
		}
	}
}
