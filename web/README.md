# PartCycle web

The web app: SvelteKit (Svelte 5) as a single-page app, Tailwind CSS 4 and
[shadcn-svelte](https://shadcn-svelte.com) components. It talks to the API in
`../server` from the browser.

## Development

Requirements: Node (version in `.node-version`) and pnpm (version in
`package.json` under `packageManager`; `corepack enable` picks it up), and
[rustup](https://rustup.rs) for the part written in Rust (`pnpm wasm` below).

```sh
pnpm install
pnpm dev          # http://localhost:5173, proxies /v1 to the API on :8080
```

To get everything at once, with example data, run `make demo` in the
repository root. Otherwise start the API first (see the
[main README](../README.md#development)) with `COOKIE_SECURE=false`, so the
session cookie works over plain HTTP. `API_URL` points the dev proxy elsewhere.

| Command          | What it does                                                      |
| ---------------- | ----------------------------------------------------------------- |
| `pnpm lint`      | Prettier check and ESLint (no warnings allowed)                   |
| `pnpm format`    | Prettier and ESLint autofixes                                     |
| `pnpm check`     | Type check with svelte-check, and `backup/` with tsc              |
| `pnpm test`      | Unit tests with Vitest                                            |
| `pnpm test:e2e`  | End-to-end tests with Playwright against the real API (below)     |
| `pnpm build`     | Static build in `build/`; unknown paths fall back to `index.html` |
| `pnpm api:types` | Regenerate `src/lib/api/schema.d.ts` from `docs/openapi.json`     |
| `pnpm tokens`    | Regenerate `src/lib/styles/tokens.css` from `design/tokens/`      |
| `pnpm wasm`      | Build the reader of Strava exports from Rust (below)              |

Building the app for a server of your own, also with the API at another address,
is described in [docs/self-hosting.md](../docs/self-hosting.md#setup).

The settings page shows the version, which the build reads from Git: the release
tag, if the commit has one, and the short commit hash.

CI runs the checks, tests and build, and fails when a generated file is out of
date: run `pnpm api:types` after the server's OpenAPI spec changed and
`pnpm tokens` after editing the design tokens.

## Rust in the browser

The import page reads a Strava export on the user's device. `wasm/` is a small
Rust crate that connects the server's own reader (`../server/crates/import`) to
JavaScript; `pnpm wasm` compiles it to WebAssembly, into `src/lib/imports/wasm/`
(not in Git). `pnpm dev` and `pnpm build` do so themselves; before the first
`pnpm check` or `pnpm lint`, run it once. The first run takes some minutes, as
it also builds `wasm-bindgen`, in the version that `wasm/Cargo.lock` names.

The crate is a Cargo workspace of its own, with its own lock file and toolchain.
The path to `import` is all it needs from `server/`. Check it with
`cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` in `wasm/`.

## Unit tests

Specs are next to what they test. In a `*.svelte.spec.ts`, Svelte is compiled as
for the browser, so effects run and the spec can use runes itself; in all others
effects never run. Neither has a DOM: what needs one is tested end to end.
When something loads or saves, also test what happens without an answer, after a
refusal, and when two answers come in the wrong order.

## Workers

Two Cloudflare Workers of the hosted version live here, next to the tools that check
and deploy them: `worker/` serves the web app, `backup/` backs up the database every
night. See [docs/deployment.md](../docs/deployment.md). Self-hosting needs neither.

## End-to-end tests

`e2e/` drives the built app in Chromium (phone and desktop size) and WebKit (the
iPhone's engine) against the real API: sign-in with an emailed code, adding bikes and parts, file and Strava
import, Intervals.icu, rides and their conflicts, logging a service, swap,
unmount, push back, settings, and the reminder email with its snooze page.
Postgres and [Mailpit](https://mailpit.axllent.org) (catches the API's email)
must run:

```sh
docker compose --profile e2e up -d db mailpit   # in the repository root
pnpm exec playwright install chromium webkit    # once
pnpm test:e2e                                   # one: --project=iphone
```

Playwright starts a stand-in for Intervals.icu
(`e2e/support/fake-intervals.ts`) and the API with `cargo run` (checking service
rules every 2 seconds instead of hourly). It serves the build with `wrangler
dev`, as the hosted version runs: with the security headers and the API at
another address. An API or web app already running on :8080 / :4173 is reused
outside CI; such an API needs the environment from `playwright.config.ts`.

Each test signs up with its own address, so tests run in parallel on one database
and never need a reset. Tests that are not about adding bikes or importing
rides set those up through the API in `e2e/support/seed.ts`. A test fails on
any script error, 404 or server error, even if the screen looked right.
`CHROMIUM_PATH` points to an installed Chromium instead of Playwright's.

### Lighthouse

`pnpm test:e2e --project=lighthouse` measures the sign-in page, the garage and a
bike page with [Lighthouse](https://github.com/GoogleChrome/lighthouse), with the
data of `make demo`. It fails when a page has an accessibility problem or loads
more than the limits in `e2e/lighthouse.spec.ts`. If a change is worth the size,
raise the limit in the same pull request.

Load times and scores vary from run to run and never fail. In CI, they are in the
summary of the run, and the full reports in the artifact
`playwright-report-lighthouse`.

## Structure

`src/lib` holds the logic, `src/lib/components` what shows it, both in the same
areas. An area may import from itself and those above it in the list, and logic
never imports a component. ESLint checks both (`areas` in `eslint.config.js`).

| Area      | What is in it                                                                                                      |
| --------- | ------------------------------------------------------------------------------------------------------------------ |
| `shared`  | Formats, days, lists from the API, toasts, undo. In components: `ui`, `day`, `loading`, `coming-soon`, `part-icon` |
| `service` | Services, reminders, their status and texts, push back, products (also `components/status`)                        |
| `parts`   | Names and places of parts, rows, history, wear, what can be done to a part, the drawing                            |
| `bikes`   | Bike page, setup guide, summary for the garage and the menu                                                        |
| `imports` | Import of files and of the Strava export, Intervals.icu                                                            |
| `rides`   | Ride lists, the same ride twice, what a ride did to the parts                                                      |

Only components: `garage`, `account`, `settings` and `app` (menu, logo, toasts)
come after these, in this order. Import from the same folder with `./`, from any
other with `#lib/`.

Views that only wide screens show are loaded when needed, so that phones do not
download them: each area lists its own in `lazy.ts` (`LazyView`). The `load` of
the page waits for `ready()`, the page calls `follow()` and shows `current`.

### Opening the app

`scripts/preload.ts` runs after the build and changes `index.html`, so that the
browser loads the scripts of the opened page and sends its first API requests
right away, not one after the other. `src/lib/api/early.ts` hands the answers to
the app. The requests per page are listed in the script. When the
`load` of such a page asks for something else, change the list, too;
`e2e/preload.spec.ts` compares both.

Icons come in three weights: `regular`, `bold` and `fill`. The build leaves the
others out (`scripts/icon-weights.ts`), add one there before using it.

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
