import type { components } from '#lib/api/schema.js';
import type { BikeType } from '#lib/bikes/bike-type.js';
import { apiUrl, offline } from '#lib/api/client.js';
import { toProblem, type Problem } from '#lib/api/problem.js';
import { forgetLists } from '#lib/shared/data.js';

type Bike = components['schemas']['Bike'];
type BikeMapping = components['schemas']['BikeMapping'];
type ImportReport = components['schemas']['ImportReport'];
type StravaSummary = components['schemas']['StravaSummary'];
type StravaImportResult = components['schemas']['StravaImportResult'];

function count(n: number, one: string, many: string): string {
	return `${String(n)} ${n === 1 ? one : many}`;
}

/** One row of "Last import": what happened to a number of rides. */
export interface ReportRow {
	kind: 'added' | 'there' | 'other' | 'failed';
	title: string;
	note: string;
}

/**
 * What an import did, only what happened; `from` names what was imported
 * ("5 files"). Rides to resolve are not in it, they need a link.
 */
export function reportRows(report: ImportReport | StravaImportResult, from: string): ReportRow[] {
	const rows: ReportRow[] = [
		{
			kind: 'added',
			title: count(report.created, 'ride added', 'rides added'),
			note: `From ${from}`
		}
	];
	if (report.duplicates > 0) {
		rows.push({
			kind: 'there',
			title: count(report.duplicates, 'ride already there', 'rides already there'),
			note: 'Skipped'
		});
	}
	if ('skipped' in report && report.skipped > 0) {
		rows.push({
			kind: 'other',
			title: count(report.skipped, 'other activity', 'other activities'),
			note: 'Not a ride, left out'
		});
	}
	if ('failed' in report && report.failed > 0) {
		rows.push({
			kind: 'failed',
			title: count(report.failed, 'file not imported', 'files not imported'),
			note: failedFiles(report).join('\n')
		});
	}
	return rows;
}

/** Two uploads as one, for files that were added while others went up. */
export function mergeReports(a: ImportReport, b: ImportReport): ImportReport {
	return {
		created: a.created + b.created,
		duplicates: a.duplicates + b.duplicates,
		conflicts: a.conflicts + b.conflicts,
		skipped: a.skipped + b.skipped,
		failed: a.failed + b.failed,
		results: [...a.results, ...b.results]
	};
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
function failedFiles(report: ImportReport): string[] {
	return report.results
		.filter((r) => r.outcome === 'failed')
		.map((r) => `${r.file}: ${r.code === null ? 'failed' : fileErrors[r.code]}`);
}

/** What happens to the rides of one bike of another service, as the select shows it. */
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
	now = new Date()
): Record<string, Choice> {
	const known = new Set(bikes.map((b) => b.id));
	const choices: Record<string, Choice> = {};
	for (const bike of summary.bikes) {
		const suggested = bike.suggested_bike_id;
		if (suggested !== null && known.has(suggested)) {
			choices[bike.key] = `bike:${suggested}`;
			continue;
		}
		const last = bike.last_ride_at;
		const old = last !== null && now.getTime() - new Date(last).getTime() > yearMs;
		choices[bike.key] = old ? 'create_retired' : 'create';
	}
	return choices;
}

/** Whether the choice makes a new bike, which can get a type. */
export function isNew(choice: Choice | undefined): boolean {
	return choice === 'create' || choice === 'create_retired';
}

/** The `bikes` of the apply request: Strava bikes without rides are left out. */
export function mappings(
	summary: StravaSummary,
	choices: Record<string, Choice>,
	types: Record<string, BikeType | undefined>
): BikeMapping[] {
	return summary.bikes
		.filter((bike) => bike.rides > 0)
		.map((bike) => mapping(bike.key, choices[bike.key] ?? 'create', types[bike.key]));
}

/** What was chosen for one bike of another service, as the API takes it. */
export function mapping(key: string, choice: Choice, type?: BikeType): BikeMapping {
	if (choice.startsWith('bike:')) {
		return { key, action: 'assign', bike_id: choice.slice('bike:'.length) };
	}
	if (choice === 'unassigned') {
		return { key, action: 'unassigned' };
	}
	return { key, action: 'create', retired: choice === 'create_retired', bike_type: type ?? null };
}

/**
 * POSTs a form, or JSON as text, with upload progress (0..1), which fetch
 * cannot report. An export can be gigabytes, so the bar matters. `path` is one of the API's,
 * starting with `/v1`. Resolves with the parsed
 * body (typed by the caller, as the API documents it), or a problem.
 */
export function upload(
	path: string,
	body: FormData | string,
	onProgress: (share: number) => void
): Promise<{ data: unknown } | { problem: Problem }> {
	return new Promise((resolve) => {
		const xhr = new XMLHttpRequest();
		xhr.open('POST', `${apiUrl}${path}`);
		xhr.withCredentials = true;
		if (typeof body === 'string') {
			xhr.setRequestHeader('Content-Type', 'application/json');
		}
		xhr.responseType = 'json';
		xhr.upload.onprogress = (event) => {
			if (event.lengthComputable) {
				onProgress(event.loaded / event.total);
			}
		};
		xhr.onload = () => {
			// Not a request of the API client, which does this itself.
			forgetLists();
			if (xhr.status >= 200 && xhr.status < 300) {
				resolve({ data: xhr.response as unknown });
			} else {
				resolve({ problem: toProblem(xhr.response, xhr.status) });
			}
		};
		xhr.onerror = () => {
			forgetLists();
			resolve({ problem: offline });
		};
		xhr.send(body);
	});
}
