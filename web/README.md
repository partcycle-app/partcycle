# flint web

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

Start the API first (see the main README) with `COOKIE_SECURE=false`, so the
session cookie works over plain HTTP. `API_URL` points the dev proxy elsewhere.

| Command          | What it does                                                      |
| ---------------- | ----------------------------------------------------------------- |
| `pnpm lint`      | Prettier check and ESLint (no warnings allowed)                   |
| `pnpm format`    | Prettier and ESLint autofixes                                     |
| `pnpm check`     | Type check with svelte-check                                      |
| `pnpm test`      | Unit tests with Vitest                                            |
| `pnpm build`     | Static build in `build/`; unknown paths fall back to `index.html` |
| `pnpm api:types` | Regenerate `src/lib/api/schema.d.ts` from `docs/openapi.json`     |

CI runs all of these and fails when the API types are out of date, so run
`pnpm api:types` after the server's OpenAPI spec changed.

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
