import type { components } from './api/schema';
import { offline } from './api/client';
import { toProblem, type Problem } from './api/problem';

type Bike = components['schemas']['Bike'];
type BikeMapping = components['schemas']['BikeMapping'];
type ImportReport = components['schemas']['ImportReport'];
type StravaSummary = components['schemas']['StravaSummary'];
type StravaImportResult = components['schemas']['StravaImportResult'];

function count(n: number, one: string, many: string): string {
	return `${String(n)} ${n === 1 ? one : many}`;
}

/** "3 rides added · 1 duplicate skipped · 1 to resolve · 1 file failed" */
export function reportLine(report: ImportReport | StravaImportResult): string {
	const parts = [count(report.created, 'ride added', 'rides added')];
	if (report.duplicates > 0) {
		parts.push(count(report.duplicates, 'duplicate skipped', 'duplicates skipped'));
	}
	if (report.conflicts > 0) {
		parts.push(`${String(report.conflicts)} to resolve`);
	}
	if ('skipped' in report && report.skipped > 0) {
		parts.push(count(report.skipped, 'not a ride', 'not rides'));
	}
	if ('failed' in report && report.failed > 0) {
		parts.push(count(report.failed, 'file failed', 'files failed'));
	}
	return parts.join(' · ');
}

const fileErrors: Record<components['schemas']['FileCode'], string> = {
	unsupported_file: 'not a FIT, GPX or TCX file',
	invalid_file: 'could not be read',
	no_timestamps: 'has no times',
	file_too_large: 'too large',
	invalid_values: 'has impossible values',
	not_a_ride: 'not a ride'
};

/** "morning.fit: could not be read", one per file that failed. */
export function failedFiles(report: ImportReport): string[] {
	return report.results
		.filter((r) => r.outcome === 'failed')
		.map(
			(r) => `${r.file}: ${r.code === null || r.code === undefined ? 'failed' : fileErrors[r.code]}`
		);
}

/** What happens to the rides of one Strava bike, as the select shows it. */
export type Choice = 'create' | 'create_retired' | 'unassigned' | `bike:${string}`;

const yearMs = 365 * 86_400_000;

/**
 * A first guess per Strava bike: the bike it was mapped to before (or one
 * of the same name), else a new bike; retired when its last ride is over a
 * year ago, so old bikes keep their history without cluttering the garage.
 */
export function defaultChoices(
	summary: StravaSummary,
	bikes: Pick<Bike, 'id'>[],
	now: Date
): Record<string, Choice> {
	const known = new Set(bikes.map((b) => b.id));
	const choices: Record<string, Choice> = {};
	for (const bike of summary.bikes) {
		const suggested = bike.suggested_bike_id;
		if (suggested !== null && suggested !== undefined && known.has(suggested)) {
			choices[bike.key] = `bike:${suggested}`;
			continue;
		}
		const last = bike.last_ride_at;
		const old =
			last !== null && last !== undefined && now.getTime() - new Date(last).getTime() > yearMs;
		choices[bike.key] = old ? 'create_retired' : 'create';
	}
	return choices;
}

/** The `bikes` of the apply request: Strava bikes without rides are left out. */
export function mappings(summary: StravaSummary, choices: Record<string, Choice>): BikeMapping[] {
	return summary.bikes
		.filter((bike) => bike.rides > 0)
		.map((bike): BikeMapping => {
			const choice = choices[bike.key] ?? 'create';
			if (choice.startsWith('bike:')) {
				return { key: bike.key, action: 'assign', bike_id: choice.slice('bike:'.length) };
			}
			if (choice === 'unassigned') {
				return { key: bike.key, action: 'unassigned' };
			}
			return { key: bike.key, action: 'create', retired: choice === 'create_retired' };
		});
}

/** The Strava import being read or waiting to be applied, kept across visits. */
const pendingKey = 'strava-import';

export function readPendingImport(storage: Pick<Storage, 'getItem'>): string | null {
	return storage.getItem(pendingKey);
}

export function savePendingImport(storage: Pick<Storage, 'setItem'>, id: string): void {
	storage.setItem(pendingKey, id);
}

export function clearPendingImport(storage: Pick<Storage, 'removeItem'>): void {
	storage.removeItem(pendingKey);
}

/**
 * POSTs a form with upload progress (0..1), which fetch cannot report. An
 * export can be gigabytes, so the bar matters. Resolves with the parsed
 * body (typed by the caller, as the API documents it), or a problem.
 */
export function uploadForm(
	url: string,
	form: FormData,
	onProgress: (share: number) => void
): Promise<{ data: unknown } | { problem: Problem }> {
	return new Promise((resolve) => {
		const xhr = new XMLHttpRequest();
		xhr.open('POST', url);
		xhr.withCredentials = true;
		xhr.responseType = 'json';
		xhr.upload.onprogress = (event) => {
			if (event.lengthComputable) {
				onProgress(event.loaded / event.total);
			}
		};
		xhr.onload = () => {
			if (xhr.status >= 200 && xhr.status < 300) {
				resolve({ data: xhr.response as unknown });
			} else {
				resolve({ problem: toProblem(xhr.response, xhr.status) });
			}
		};
		xhr.onerror = () => {
			resolve({ problem: offline });
		};
		xhr.send(form);
	});
}
