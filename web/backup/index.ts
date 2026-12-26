// The nightly backup of the hosted database (wrangler.jsonc). A Worker cannot run
// pg_dump, so it starts a container that does (Dockerfile, backup.sh).
import {
	DurableObject,
	WorkerEntrypoint,
	WorkflowEntrypoint,
	type WorkflowEvent,
	type WorkflowStep
} from 'cloudflare:workers';

/** For one try. A backup takes about a minute. */
const TIMEOUT_MS = 15 * 60_000;
/** Only exists inside of the container, where `Upload` answers it. */
const UPLOAD_HOST = 'upload.internal';

/** One backup, every night. Tries again when it fails, and then sends an email. */
export class Backup extends WorkflowEntrypoint<Cloudflare.Env> {
	override async run(_event: WorkflowEvent<unknown>, step: WorkflowStep): Promise<string> {
		try {
			return await step.do(
				'back up the database',
				{
					retries: { limit: 2, delay: '10 minutes', backoff: 'constant' },
					// Longer than the container's own limit, which also stops it.
					timeout: '20 minutes'
				},
				// Personal data: the container runs in the EU because this object does.
				() => this.env.DATABASE.jurisdiction('eu').getByName('database').backUp()
			);
		} catch (error) {
			await step.do('send an email', () => this.report(String(error)));
			throw error;
		}
	}

	private async report(problem: string): Promise<void> {
		if (this.env.ALERT_EMAIL === undefined) {
			return;
		}
		await this.env.EMAIL.send({
			from: 'alerts@partcycle.app',
			to: this.env.ALERT_EMAIL,
			subject: 'PartCycle: the backup failed',
			text: [
				`Tonight's backup of the database failed: ${problem}.`,
				'The next one is tomorrow night. The older ones are still there.',
				'What to do: https://github.com/partcycle-app/partcycle/blob/main/docs/deployment.md#backups'
			].join('\n\n')
		});
	}
}

/** Runs the container. There is only one, called "database". */
export class Database extends DurableObject {
	/** Returns the name of the stored dump. */
	async backUp(): Promise<string> {
		const { container } = this.ctx;
		if (container === undefined) {
			throw new Error('no container is configured');
		}
		if (!this.env.DATABASE_URL) {
			throw new Error('the secret DATABASE_URL is not set');
		}
		// Left over from a try that was cut off.
		if (container.running) {
			await container.destroy();
		}

		// A new name for every try: the bucket never lets a dump be overwritten.
		const key = `partcycle-${new Date().toISOString().slice(0, 16).replace(':', '')}Z.dump`;
		await container.interceptOutboundHttp(UPLOAD_HOST, this.ctx.exports.Upload({ props: { key } }));
		container.start({
			image: container.images.backup,
			instance: 'basic',
			env: { DATABASE_URL: this.env.DATABASE_URL, UPLOAD_URL: `http://${UPLOAD_HOST}/` },
			// For the database, which is not at Cloudflare.
			enableInternet: true
		});
		const timeout = setTimeout(() => {
			void container.destroy(new Error('it took too long'));
		}, TIMEOUT_MS);
		try {
			// Fails unless the script ends without an error.
			await container.monitor();
		} finally {
			clearTimeout(timeout);
		}
		return key;
	}
}

/**
 * Stores what the container sends. So the container has no access to the bucket and
 * cannot choose the name.
 */
export class Upload extends WorkerEntrypoint<Cloudflare.Env, { key: string }> {
	override async fetch(request: Request): Promise<Response> {
		if (request.method !== 'PUT' || request.body === null) {
			return new Response(null, { status: 405 });
		}
		// Refused by the bucket if anything got lost on the way.
		const sha256 = request.headers.get('Checksum');
		if (sha256 === null) {
			return new Response(null, { status: 400 });
		}
		await this.env.BUCKET.put(this.ctx.props.key, request.body, { sha256 });
		return new Response(null, { status: 201 });
	}
}

export default {
	/** Has no address; the workflow is all there is. */
	fetch(): Response {
		return new Response('Not found', { status: 404 });
	}
};
