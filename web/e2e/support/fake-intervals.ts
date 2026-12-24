/**
 * Stands in for Intervals.icu: the few calls the API makes, and the page
 * where a user gives access. Every key or token is an account of its own
 * with the same bikes and rides, so tests can run in parallel; the key
 * `unknown` is none. Run by Playwright (playwright.config.ts).
 */
import { createServer, type IncomingMessage } from 'node:http';
import { intervalsUrl } from './env.ts';

/** What a test changed about an account, by key. */
interface Account {
	revoked?: boolean;
	newRide?: boolean;
}
const accounts = new Map<string, Account>();

const gear = [
	{ id: 'b1', name: 'Grinder', type: 'Bike', distance: 2_480_000 },
	{ id: 'b2', name: 'Trail bike', type: 'Bike', distance: 910_000 },
	{ id: 'b3', name: 'Old racer', type: 'Bike', distance: 15_300_000, retired: '2024-05-01' },
	{ id: 'c1', name: 'Chain', type: 'Chain', component: true },
	{ id: 's1', name: 'Shoes', type: 'Shoes' }
];

function ride(key: string, id: number, name: string, hoursAgo: number, bike?: string) {
	return {
		id: `${String(id)}-${key}`,
		start_date: new Date(Date.now() - hoursAgo * 3_600_000).toISOString().slice(0, 19) + 'Z',
		type: 'Ride',
		name,
		distance: 24_000,
		moving_time: 3600,
		elapsed_time: 3700,
		total_elevation_gain: 310,
		source: 'GARMIN_CONNECT',
		device_name: 'Edge 840',
		gear: bike === undefined ? undefined : { id: bike }
	};
}

function rides(key: string): unknown[] {
	return [
		ride(key, 1, 'Forest loop', 30, 'b1'),
		ride(key, 2, 'Trail evening', 54, 'b2'),
		ride(key, 3, 'Borrowed bike', 78),
		{
			id: `4-${key}`,
			start_date_local: '2026-01-04T09:00:00',
			source: 'STRAVA',
			_note: 'STRAVA activities are not available via the API'
		},
		...(accounts.get(key)?.newRide === true ? [ride(key, 5, 'Fresh ride', 3, 'b1')] : [])
	];
}

async function body(request: IncomingMessage): Promise<string> {
	let text = '';
	for await (const chunk of request) {
		text += String(chunk);
	}
	return text;
}

/** The token (OAuth) or the password of `API_KEY:<key>`. */
function keyOf(request: IncomingMessage): string {
	const [scheme, value = ''] = (request.headers.authorization ?? '').split(' ');
	return scheme === 'Basic'
		? Buffer.from(value, 'base64').toString().replace('API_KEY:', '')
		: value;
}

const athlete = (key: string) => ({ id: `i${key}`, name: 'Sam Rider' });

async function answer(request: IncomingMessage, url: URL): Promise<[number, unknown]> {
	if (url.pathname === '/') {
		return [200, 'ok'];
	}
	if (url.pathname === '/oauth/authorize') {
		const back = (params: Record<string, string>) => {
			const target = new URL(url.searchParams.get('redirect_uri') ?? '');
			target.search = new URLSearchParams({
				...params,
				state: url.searchParams.get('state') ?? ''
			}).toString();
			return target.href.replaceAll('&', '&amp;');
		};
		return [
			200,
			`<!doctype html><title>Fake Intervals.icu</title>
			<a href="${back({ code: crypto.randomUUID() })}">Allow</a>
			<a href="${back({ error: 'access_denied' })}">Deny</a>`
		];
	}
	if (url.pathname === '/api/oauth/token') {
		const code = new URLSearchParams(await body(request)).get('code') ?? '';
		return [200, { access_token: code, scope: 'ACTIVITY:READ', athlete: athlete(code) }];
	}
	if (url.pathname.startsWith('/test/')) {
		const key = url.pathname.slice('/test/'.length);
		accounts.set(key, JSON.parse(await body(request)) as Account);
		return [200, {}];
	}
	const key = keyOf(request);
	if (key === '' || key === 'unknown' || accounts.get(key)?.revoked === true) {
		return [401, {}];
	}
	if (url.pathname.endsWith('/gear')) {
		return [200, gear];
	}
	if (url.pathname.endsWith('/activities')) {
		return [200, rides(key)];
	}
	return [200, url.pathname.endsWith('/disconnect-app') ? {} : athlete(key)];
}

createServer((request, response) => {
	void answer(request, new URL(request.url ?? '/', intervalsUrl)).then(([status, content]) => {
		const html = typeof content === 'string';
		response.writeHead(status, { 'Content-Type': html ? 'text/html' : 'application/json' });
		response.end(html ? content : JSON.stringify(content));
	});
}).listen(Number(new URL(intervalsUrl).port));
