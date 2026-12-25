// The Cloudflare Worker behind app.partcycle.app (wrangler.jsonc). Cloudflare
// serves the built files itself, and index.html for the app's pages.

interface Env {
	/** Where the API runs. */
	API_URL: string;
}

export default {
	/** Only for files that do not exist, e.g. scripts of an older version. */
	fetch(): Response {
		return new Response('Not found', { status: 404 });
	},

	/**
	 * Wakes the API every hour. It stops itself when nobody uses it, and on
	 * its start it sends reminders and reads new rides.
	 */
	async scheduled(_event: unknown, env: Env): Promise<void> {
		const response = await fetch(new URL('/healthz', env.API_URL));
		if (!response.ok) {
			throw new Error(`the API answered ${String(response.status)}`);
		}
	}
};
