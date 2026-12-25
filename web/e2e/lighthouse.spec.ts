import { appendFileSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium, type BrowserContext, type TestInfo } from '@playwright/test';
import lighthouse, { type RunnerResult } from 'lighthouse';
import { seedDemo } from '../scripts/demo/seed.ts';
import { webUrl } from './support/env.ts';
import { expect, ok, test } from './support/fixtures.ts';

// Lighthouse on the built app, as a phone on a slow network with an empty cache.
//
// Sizes are the same in every run, so they have limits. Times and scores vary
// with the machine: they only go into the report.

/** KiB as transferred. Raise them on purpose, not by accident. */
interface Limits {
	script: number;
	/** All files of the app: scripts, styles, fonts, icons. */
	app: number;
}

const signedOut: Limits = { script: 230, app: 335 };
const signedIn: Limits = { script: 415, app: 520 };

/** Lighthouse suggests several runs, as single ones can be far off. */
const RUNS = 3;

type Report = RunnerResult['lhr'];

interface Request {
	url: string;
	resourceType?: string;
	transferSize: number;
}

/** KiB of the requests that match. */
function size(report: Report, matches: (request: Request) => boolean): number {
	const details = report.audits['network-requests']?.details;
	if (details?.type !== 'table') {
		throw new Error('Lighthouse reported no requests');
	}
	const requests = details.items as unknown as Request[];
	return requests.filter(matches).reduce((sum, { transferSize }) => sum + transferSize, 0) / 1024;
}

const performance = ({ report }: { report: Report }): number =>
	report.categories.performance?.score ?? 0;

/** Points out of 100, as Lighthouse shows them. */
const points = (report: Report, category: string): string => {
	const score = report.categories[category]?.score;
	return typeof score === 'number' ? String(Math.round(score * 100)) : '–';
};

/** Adds a line to the summary of the CI job, or prints it. */
function summarize(line: string): void {
	const file = process.env.GITHUB_STEP_SUMMARY;
	if (file === undefined) {
		process.stdout.write(`${line}\n`);
	} else {
		appendFileSync(file, `${line}\n`);
	}
}

/**
 * Measures a page in a browser of its own: Lighthouse connects to a port, and
 * sees only the cookies of the browser's default context.
 */
async function measure(
	name: string,
	path: string,
	limits: Limits,
	testInfo: TestInfo,
	cookies: Awaited<ReturnType<BrowserContext['cookies']>> = []
): Promise<void> {
	const profile = testInfo.outputPath(`profile-${name}`);
	const browser = await chromium.launchPersistentContext(profile, {
		executablePath: process.env.CHROMIUM_PATH,
		args: ['--remote-debugging-port=0']
	});
	const runs: { report: Report; html: string }[] = [];
	try {
		await browser.addCookies(cookies);
		const [port] = readFileSync(join(profile, 'DevToolsActivePort'), 'utf8').split('\n');
		// One more try than needed: now and then, a run ends without times.
		for (let attempt = 0; attempt <= RUNS && runs.length < RUNS; attempt++) {
			const result = await lighthouse(webUrl + path, {
				port: Number(port),
				output: 'html',
				logLevel: 'error',
				// SEO does not matter: search engines never get past the sign-in.
				onlyCategories: ['performance', 'accessibility', 'best-practices']
			});
			if (result !== undefined && typeof result.lhr.categories.performance?.score === 'number') {
				runs.push({ report: result.lhr, html: String(result.report) });
			}
		}
	} finally {
		await browser.close();
	}

	const median = runs.sort((a, b) => performance(a) - performance(b))[Math.floor(runs.length / 2)];
	if (median === undefined) {
		throw new Error(`${name}: no Lighthouse run succeeded`);
	}
	const { report, html } = median;
	await testInfo.attach(`lighthouse-${name}`, { body: html, contentType: 'text/html' });

	const script = size(report, ({ resourceType }) => resourceType === 'Script');
	const app = size(report, ({ url }) => url.startsWith(webUrl));
	const api = size(report, ({ url }) => !url.startsWith(webUrl));
	const time = (audit: string): string => report.audits[audit]?.displayValue ?? '–';
	summarize(
		`| ${[
			name,
			`${script.toFixed(0)} of ${String(limits.script)} KiB`,
			`${app.toFixed(0)} of ${String(limits.app)} KiB`,
			`${api.toFixed(0)} KiB`,
			points(report, 'accessibility'),
			points(report, 'best-practices'),
			points(report, 'performance'),
			time('first-contentful-paint'),
			time('largest-contentful-paint'),
			time('total-blocking-time')
		].join(' | ')} |`
	);

	expect.soft(report.finalDisplayedUrl, `${name}: opened the right page`).toBe(webUrl + path);
	expect.soft(script, `${name}: KiB of scripts`).toBeLessThanOrEqual(limits.script);
	expect.soft(app, `${name}: KiB of all files of the app`).toBeLessThanOrEqual(limits.app);
	const inaccessible = report.categories.accessibility?.auditRefs
		.filter(({ id, weight }) => weight > 0 && report.audits[id]?.score === 0)
		.map(({ id }) => id);
	expect.soft(inaccessible, `${name}: accessibility`).toEqual([]);
}

// One after the other: side by side, they would slow each other down.
test.describe.configure({ mode: 'default', timeout: 3 * 60_000 });

test.beforeAll(() => {
	summarize(`### Lighthouse

Fails above the limits for scripts and all files of the app, and on accessibility problems.
The rest is for information: times vary from run to run.

| Page | Scripts | App | API | Accessibility | Best practices | Performance | First content | Largest content | Blocked |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |`);
});

test('the sign-in page is light and accessible', async ({ noErrors: _ }, testInfo) => {
	await measure('sign-in', '/sign-in', signedOut, testInfo);
});

test('garage and bike page are light and accessible', async ({ context, user }, testInfo) => {
	await seedDemo(user.api);
	const [bike] = ok(await user.api.GET('/v1/bikes')).items;
	const cookies = await context.cookies();
	await measure('garage', '/', signedIn, testInfo, cookies);
	await measure('bike', `/bikes/${bike?.id ?? ''}`, signedIn, testInfo, cookies);
});
