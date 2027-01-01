/** What the worker that reads the export says. */
export type ExportMessage =
	| { kind: 'progress'; done: number; total: number }
	| { kind: 'read'; json: string }
	| { kind: 'failed'; code: string };

/** Why a ZIP is not an export we can read; the server would say the same. */
const exportErrors: Record<string, string> = {
	not_a_zip: 'That file is not a ZIP. Choose the export as Strava sent it.',
	no_activities_csv: 'The ZIP has no activities.csv. Is it the export from Strava?',
	unknown_csv_layout: 'We could not read this export’s activities.csv.',
	export_too_large: 'The export holds more rides or files than we can read.'
};

/** The text for an error code of reading an export, `null` if the file is not to blame. */
export function exportError(code: string): string | null {
	return exportErrors[code] ?? null;
}

/**
 * Reads a Strava export on this device. Resolves with what it holds, as the
 * body of `POST /v1/strava-imports/parsed`, or why it is no export we can
 * read, or `null` if this browser cannot read it: then the server has to.
 */
export function readExport(
	file: File,
	onProgress: (done: number, total: number) => void
): Promise<{ json: string } | { message: string } | null> {
	return new Promise((resolve) => {
		let worker: Worker;
		try {
			worker = new Worker(new URL('./strava.worker.ts', import.meta.url), { type: 'module' });
		} catch {
			resolve(null);
			return;
		}
		const finish = (result: { json: string } | { message: string } | null): void => {
			worker.terminate();
			resolve(result);
		};
		worker.onmessage = ({ data }: MessageEvent<ExportMessage>) => {
			switch (data.kind) {
				case 'progress':
					onProgress(data.done, data.total);
					break;
				case 'read':
					finish({ json: data.json });
					break;
				case 'failed': {
					const message = exportError(data.code);
					finish(message === null ? null : { message });
				}
			}
		};
		// The worker itself did not load.
		worker.onerror = (event) => {
			event.preventDefault();
			finish(null);
		};
		worker.postMessage(file);
	});
}
