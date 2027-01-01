// Reads a Strava export with the Rust code of the server, compiled to
// WebAssembly (server/crates/import-wasm). In a worker, as it keeps a thread
// busy for seconds and only workers can read files synchronously.
import type { ExportMessage } from './read-export.js';
import init, { readExport } from './wasm/import_wasm.js';

/** Only in workers, so not among the types of a web page. */
declare class FileReaderSync {
	readAsArrayBuffer(blob: Blob): ArrayBuffer;
}

const reply = (message: ExportMessage): void => {
	postMessage(message);
};

addEventListener('message', (event: MessageEvent<File>) => {
	void read(event.data);
});

async function read(file: File): Promise<void> {
	try {
		await init();
		const reader = new FileReaderSync();
		const json = readExport(
			BigInt(file.size),
			(offset: number, length: number) =>
				new Uint8Array(reader.readAsArrayBuffer(file.slice(offset, offset + length))),
			(done: number, total: number) => {
				reply({ kind: 'progress', done, total });
			}
		);
		reply({ kind: 'read', json });
	} catch (error) {
		// The Rust code throws the code of the error, everything else is unexpected.
		reply({ kind: 'failed', code: typeof error === 'string' ? error : 'internal' });
	}
}
