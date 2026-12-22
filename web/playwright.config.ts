import { defineConfig, devices } from '@playwright/test';
import { apiUrl, webUrl } from './e2e/support/env.ts';

// End-to-end tests: the built web app against the real API.
//
// Postgres and Mailpit must already run (`docker compose --profile e2e up -d
// db mailpit` in the repository root). Playwright starts the API with
// `cargo run` and serves the web build with `vite preview`, which proxies
// `/v1` to the API like the dev server does.

const ci = process.env.CI !== undefined;

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: true,
	forbidOnly: ci,
	retries: ci ? 1 : 0,
	reporter: ci ? [['list'], ['html', { open: 'never' }]] : 'list',
	use: {
		baseURL: webUrl,
		trace: 'retain-on-failure',
		launchOptions: {
			// A Chromium that is already installed, e.g. in a container image.
			executablePath: process.env.CHROMIUM_PATH
		}
	},
	projects: [
		{ name: 'mobile', use: { ...devices['Pixel 7'] } },
		{ name: 'desktop', use: { ...devices['Desktop Chrome'] } }
	],
	webServer: [
		{
			command: 'cargo run --quiet --manifest-path ../server/Cargo.toml -p api',
			url: `${apiUrl}/readyz`,
			reuseExistingServer: !ci,
			// The first build compiles the whole server.
			timeout: 10 * 60_000,
			env: {
				DATABASE_URL:
					process.env.DATABASE_URL ?? 'postgres://postgres:postgres@localhost:5432/flint',
				SMTP_URL: process.env.SMTP_URL ?? 'smtp://localhost:1025',
				MAIL_FROM: 'Flint <noreply@flint.test>',
				WEB_URL: webUrl,
				COOKIE_SECURE: 'false',
				// Reminders within seconds instead of the hourly check.
				REMINDER_CHECK_SECS: '2',
				RUST_LOG: 'warn'
			}
		},
		{
			command: 'pnpm build && pnpm preview --port 4173 --strictPort',
			url: webUrl,
			reuseExistingServer: !ci,
			timeout: 3 * 60_000,
			env: { API_URL: apiUrl }
		}
	]
});
