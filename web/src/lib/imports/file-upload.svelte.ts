import type { components } from '#lib/api/schema.js';
import { mergeReports, uploadForm } from './import.js';

type ImportReport = components['schemas']['ImportReport'];

/** Where uploaded rides go: "default", a bike id, or "none" for unassigned. */
export type UploadTarget = string;

/** The upload of single rides (FIT, GPX, TCX). */
export class FileUpload {
	/** Share of the running upload, 0 to 1; `null` without one. */
	share = $state<number | null>(null);
	/** Why files were refused. */
	error = $state<string | null>(null);
	/** What the last upload brought. */
	last = $state<{ files: number; report: ImportReport } | null>(null);
	/** Added while others upload; each keeps the bike chosen for it. */
	#waiting = $state.raw<{ files: File[]; target: UploadTarget }[]>([]);

	readonly busy = $derived(this.share !== null);

	/** "Uploading 40 %, then 3 more" */
	readonly progress = $derived.by(() => {
		const more = this.#waiting.reduce((sum, batch) => sum + batch.files.length, 0);
		return `Uploading ${String(Math.floor((this.share ?? 0) * 100))} %${more === 0 ? '' : `, then ${String(more)} more`}`;
	});

	/** Uploads now, or after what is uploading. Resolves with whether this run brought rides. */
	async upload(files: File[], target: UploadTarget): Promise<boolean> {
		if (files.length === 0) {
			return false;
		}
		this.#waiting = [...this.#waiting, { files, target }];
		if (this.busy) {
			return false;
		}
		this.error = null;
		this.last = null;
		let imported = false;
		for (let batch = this.#waiting[0]; batch !== undefined; batch = this.#waiting[0]) {
			this.#waiting = this.#waiting.slice(1);
			imported = (await this.#send(batch.files, batch.target)) || imported;
		}
		this.share = null;
		return imported;
	}

	async #send(files: File[], target: UploadTarget): Promise<boolean> {
		const form = new FormData();
		for (const file of files) {
			form.append('files', file);
		}
		if (target === 'none') {
			form.append('unassigned', 'true');
		} else if (target !== 'default') {
			form.append('bike_id', target);
		}
		this.share = 0;
		const result = await uploadForm('/v1/activities/import', form, (share) => {
			this.share = share;
		});
		if ('problem' in result) {
			this.error =
				result.problem.status === 413
					? 'Too much at once: upload at most 100 MB and 2,000 files per batch.'
					: result.problem.code === 'uploads_busy'
						? 'Many riders are uploading right now. Try again in a minute.'
						: (result.problem.detail ?? result.problem.title);
			return false;
		}
		const report = result.data as ImportReport;
		this.last =
			this.last === null
				? { files: files.length, report }
				: {
						files: this.last.files + files.length,
						report: mergeReports(this.last.report, report)
					};
		return true;
	}
}
