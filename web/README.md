# PartCycle web

The web app: SvelteKit (Svelte 5) as a single-page app, Tailwind CSS 4 and
[shadcn-svelte](https://shadcn-svelte.com) components. It talks to the API in
`../server` from the browser.

## Development

Requirements: Node (version in `.node-version`) and pnpm (version in
`package.json` under `packageManager`; `corepack enable` picks it up).

```sh
pnpm install
pnpm dev          # http://localhost:5173, proxies /v1 to the API on :8080
```

To get everything at once, with example data, run `make demo` in the
repository root. Otherwise start the API first (see the main README) with `COOKIE_SECURE=false`, so the
session cookie works over plain HTTP. `API_URL` points the dev proxy elsewhere.

| Command          | What it does                                                      |
| ---------------- | ----------------------------------------------------------------- |
| `pnpm lint`      | Prettier check and ESLint (no warnings allowed)                   |
| `pnpm format`    | Prettier and ESLint autofixes                                     |
| `pnpm check`     | Type check with svelte-check                                      |
| `pnpm test`      | Unit tests with Vitest                                            |
| `pnpm test:e2e`  | End-to-end tests with Playwright against the real API (below)     |
| `pnpm build`     | Static build in `build/`; unknown paths fall back to `index.html` |
| `pnpm api:types` | Regenerate `src/lib/api/schema.d.ts` from `docs/openapi.json`     |
| `pnpm tokens`    | Regenerate `src/lib/styles/tokens.css` from `design/tokens/`      |

`VITE_API_URL=https://api.example.com pnpm build` builds the app for an API at
another address (its `WEB_URL` must then be the app's); without it, the app
calls `/v1` at its own. The build also writes `_headers`, the security headers
in Cloudflare's format; other web servers need them set by hand.

The settings page shows the version, which the build reads from Git: the release
tag, if the commit has one, and the short commit hash.

CI runs the checks, tests and build, and fails when a generated file is out of
date: run `pnpm api:types` after the server's OpenAPI spec changed and
`pnpm tokens` after editing the design tokens.

## End-to-end tests

`e2e/` drives the built app in Chromium (phone and desktop size) against the
real API: sign-in with an emailed code, adding bikes and parts, file and Strava
import, Intervals.icu, rides and their conflicts, logging a service, swap,
unmount, push back, settings, and the reminder email with its snooze page.
Postgres and
[Mailpit](https://mailpit.axllent.org) (catches the API's email) must run:

```sh
docker compose --profile e2e up -d db mailpit   # in the repository root
pnpm exec playwright install chromium           # once
pnpm test:e2e
```

Playwright starts a stand-in for Intervals.icu
(`e2e/support/fake-intervals.ts`) and the API with `cargo run` (checking service rules every 2
seconds instead of hourly) and serves the build with `wrangler dev`, as
Cloudflare does: with the security headers and the API at another address. An API
or web app already running on :8080 / :4173 is reused outside CI; such an API
needs the environment from `playwright.config.ts`. Each test
signs up with its own address, so tests run in parallel on one database
and never need a reset. Tests that are not about adding bikes or importing
rides set those up through the API in `e2e/support/seed.ts`. A test fails on
any script error, 404 or server error, even if the screen looked right.
`CHROMIUM_PATH` points to an installed Chromium instead of Playwright's.

## Deployment

`wrangler.jsonc` describes the hosted app on Cloudflare Workers: the files in
`build/` and the small Worker in `worker/`, which wakes the API every hour.
`.github/workflows/deploy.yml` deploys it, see [Hosting](../README.md#hosting).

## Conventions

- TypeScript in every `<script>`, runes mode everywhere.
- Lints: typescript-eslint `strict-type-checked` and `stylistic-type-checked`,
  eslint-plugin-svelte `recommended`, plus a few restrictions (no `console`,
  no inline styles, `===` only, exhaustive `switch`). An `eslint-disable`
  that no longer matches anything is an error.
- TypeScript stays on 6.x until typescript-eslint supports TypeScript 7.
- API calls go through `api` in `src/lib/api/client.ts`; errors are RFC 9457
  problem details (`toProblem` in `src/lib/api/problem.ts`).
- UI components: add them with `pnpm dlx shadcn-svelte@latest add <name>`.

## Dependencies

pnpm installs only releases that are at least 3 days old and runs no install
scripts unless a package is listed under `allowBuilds` in
`pnpm-workspace.yaml`. Dependabot waits the same 3 days.
