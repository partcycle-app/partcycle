import { defineConfig, devices } from '@playwright/test';
import { apiUrl, intervalsUrl, legalUrls, webUrl } from './e2e/support/env.ts';

// End-to-end tests: the built web app against the real API.
//
// Postgres and Mailpit must already run (`docker compose --profile e2e up -d
// db mailpit` in the repository root). Playwright starts the API with
// `cargo run` and serves the web build like Cloudflare does in production,
// with the same headers, and with the API at another address.

const ci = process.env.CI !== undefined;

// A Chromium that is already installed, e.g. in a container image.
const chromium = { executablePath: process.env.CHROMIUM_PATH };

// Runs as a project of its own and brings its own browser.
const lighthouse = 'lighthouse.spec.ts';

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: true,
	testIgnore: lighthouse,
	forbidOnly: ci,
	retries: ci ? 1 : 0,
	reporter: ci ? [['list'], ['html', { open: 'never' }]] : 'list',
	use: {
		baseURL: webUrl,
		trace: 'retain-on-failure'
	},
	projects: [
		{ name: 'mobile', use: { ...devices['Pixel 7'], launchOptions: chromium } },
		{ name: 'desktop', use: { ...devices['Desktop Chrome'], launchOptions: chromium } },
		// WebKit, the engine of every browser on the iPhone.
		{ name: 'iphone', use: { ...devices['iPhone 15'] } },
		{
			name: 'lighthouse',
			testIgnore: [],
			testMatch: lighthouse,
			use: { launchOptions: chromium }
		}
	],
	webServer: [
		{
			command: 'node e2e/support/fake-intervals.ts',
			url: intervalsUrl,
			reuseExistingServer: !ci
		},
		{
			command: 'cargo run --quiet --manifest-path ../server/Cargo.toml -p api',
			url: `${apiUrl}/readyz`,
			reuseExistingServer: !ci,
			// The first build compiles the whole server.
			timeout: 10 * 60_000,
			env: {
				DATABASE_URL:
					process.env.DATABASE_URL ?? 'postgres://postgres:postgres@localhost:5432/partcycle',
				SMTP_URL: process.env.SMTP_URL ?? 'smtp://localhost:1025',
				MAIL_FROM: 'PartCycle <noreply@partcycle.test>',
				WEB_URL: webUrl,
				API_URL: apiUrl,
				COOKIE_SECURE: 'false',
				// Reminders within seconds instead of the hourly check.
				REMINDER_CHECK_SECS: '2',
				// Only for this database: seals the made-up accounts below.
				TOKEN_ENCRYPTION_KEY: 'e2'.repeat(32),
				INTERVALS_BASE_URL: intervalsUrl,
				INTERVALS_CLIENT_ID: 'partcycle-e2e',
				INTERVALS_CLIENT_SECRET: 'e2e',
				INTERVALS_REDIRECT_URI: `${webUrl}/integrations/intervals/callback`,
				INTERVALS_ALLOW_API_KEY: 'true',
				RUST_LOG: 'warn'
			}
		},
		{
			command: 'pnpm build && pnpm exec wrangler dev --port 4173',
			url: webUrl,
			reuseExistingServer: !ci,
			// The first build compiles the Rust part and its tool.
			timeout: 10 * 60_000,
			env: {
				VITE_API_URL: apiUrl,
				VITE_TERMS_URL: legalUrls.terms,
				VITE_PRIVACY_URL: legalUrls.privacy,
				WRANGLER_SEND_METRICS: 'false'
			}
		}
	]
});
