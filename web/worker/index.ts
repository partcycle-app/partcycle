// The Cloudflare Worker behind app.partcycle.app (wrangler.jsonc). Cloudflare
// serves the built files itself, and index.html for the app's pages.

export interface Env {
	/** Where the API runs. */
	API_URL: string;
	/** Who hears about an API that does not answer. A secret; unset: nobody. */
	ALERT_EMAIL?: string;
	EMAIL: {
		send(message: { from: string; to: string; subject: string; text: string }): Promise<unknown>;
	};
}

const TRIES = 3;
/** Between two tries. Long enough for a restart or a deployment. */
const PAUSE_MS = 60_000;
/** For one try. The API may have to start first. */
const TIMEOUT_MS = 60_000;

/** Asks whether the API and its database work. Returns what is wrong. */
async function check(url: URL): Promise<string | null> {
	try {
		const response = await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
		return response.ok ? null : `it answered ${String(response.status)}`;
	} catch (error) {
		return String(error);
	}
}

export default {
	/** Only for files that do not exist, e.g. scripts of an older version. */
	fetch(): Response {
		return new Response('Not found', { status: 404 });
	},

	/**
	 * Wakes the API every hour. It stops itself when nobody uses it, and on
	 * its start it sends reminders and reads new rides. If it does not come
	 * up, an email says so.
	 */
	async scheduled(_event: unknown, env: Env): Promise<void> {
		const url = new URL('/readyz', env.API_URL);
		let problem = await check(url);
		for (let tries = 1; problem !== null && tries < TRIES; tries++) {
			await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
			problem = await check(url);
		}
		if (problem === null) {
			return;
		}

		if (env.ALERT_EMAIL !== undefined) {
			await env.EMAIL.send({
				from: 'alerts@partcycle.app',
				to: env.ALERT_EMAIL,
				subject: 'PartCycle: the API is down',
				text: [
					`${url.href} failed ${String(TRIES)} times in a row: ${problem}.`,
					'The next check is in an hour. Until then the app does not work, and no reminders are sent.',
					'What to do: https://github.com/partcycle-app/partcycle/blob/main/docs/deployment.md#going-back-to-an-earlier-version'
				].join('\n\n')
			});
		}
		throw new Error(`the API is down: ${problem}`);
	}
};
