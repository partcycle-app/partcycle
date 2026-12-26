import type * as index from './index.js';

// What wrangler.jsonc gives to index.ts.
declare global {
	namespace Cloudflare {
		interface GlobalProps {
			mainModule: typeof index;
		}
		interface Env {
			BACKUP: Workflow;
			DATABASE: DurableObjectNamespace<index.Database>;
			BUCKET: R2Bucket;
			EMAIL: SendEmail;
			/** Which database to back up. A secret. */
			DATABASE_URL?: string;
			/** Who hears about a failed backup. A secret; unset: nobody. */
			ALERT_EMAIL?: string;
		}
	}
}
