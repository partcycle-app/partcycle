# PartCycle

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/partcycle-logo-dark-bg.svg">
  <img src="docs/images/partcycle-logo-light-bg.svg" alt="" height="64">
</picture>

An open-source tracker for bicycle components: mounting, distance, hours,
maintenance and wear. Built for people who wrench on their own bikes and care
about owning their data.

What sets it apart:

- **Nested and rotating components.** A wheelset with tyre, cassette and rotors
  moves between bikes as one unit; chains rotate on a bike. Mileage follows the
  mount tree over time.
- **Usage computed on read.** Distance and hours are never stored on a component.
  They are derived from activities and mount intervals, so late imports and
  corrected mounts are right immediately.
- **Service reminders** by distance, riding time or calendar time, per part.
  They arrive by email and can be snoozed, or pushed back after an inspection.
- **Measured wear.** Chain elongation, tread, pad and rotor thickness are
  recorded over time and compared with the wear limit.
- **Several data sources.** FIT, GPX and TCX files, Intervals.icu, and the
  history from a Strava bulk export. Only a slim summary of each ride is kept,
  no tracks.

Planned: wear forecasts calibrated with those measurements and later weighted
by weather and surface, and a full data export.

## Status

In closed alpha: a hosted version runs at `app.partcycle.app` for invited
testers. There is no release yet, so expect changes if you run it yourself.

The web app runs on phones and computers and can be installed on the home
screen. It covers setting up bikes and parts, the garage with due services, the
stock of spare parts, logging services and measurements, swapping parts, and
rides with what each one did to the parts. Rides come from Intervals.icu, files
or a Strava export. Functions still to come are marked "Coming soon" in the app.

## Development

Requirements: Docker and [rustup](https://rustup.rs), which installs the
toolchain pinned in `server/rust-toolchain.toml`. The web app also needs Node
and pnpm, see [web/README.md](web/README.md).

We track the latest stable releases. The minimum supported version is
**PostgreSQL 19**; the server refuses to start on anything older. CI and
`compose.yaml` run the newest PostgreSQL major.

```sh
docker compose up -d db
cd server
cp .env.example .env
set -a; . ./.env; set +a     # export the settings to the server
cargo run -p api             # runs migrations, listens on :8080
```

Then start the web app in a second terminal and open <http://localhost:5173>.
The login code appears in the server's log. For an app with example data, use the
[demo](#demo-with-example-data) instead.

```sh
cd web
pnpm install
pnpm dev                     # proxies /v1 to the API on :8080
```

### Demo with example data

```sh
make demo         # Ctrl+C stops it, the data stays
make demo-lan     # also open to phones in your network
make demo-reset   # start over with fresh data
```

Starts everything: Postgres and Mailpit in Docker, the API, and the web app on
http://localhost:5173. It also needs Node and pnpm (see
[web/README.md](web/README.md)). Sign in as `demo@example.com`; the login code
and the reminders arrive in Mailpit on http://localhost:8025.

The account has a gravel bike, a road bike, a hardtail and a trail bike with
14 months of rides, services and swapped parts, some of it due or worn out.
Dates count back from the day the data was created, so reset it when it gets
old. It lives in a database of its own (`partcycle_demo`), apart from the
`partcycle` one above. The data is in `web/scripts/demo/`.

To try it on a phone, run `make demo-lan` and open the address it prints. The
phone must be in the same network. Read the login code in Mailpit on the
computer: only the web app is open to the network. Anyone in that network can
open it, so use this at home only.

Phones install the app on the home screen only over HTTPS. For that, run
`make demo` and, in a second terminal, a
[Cloudflare Quick Tunnel](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)
(cloudflared 2026.9.2 or later, no account needed):

```sh
cloudflared tunnel --url http://localhost:5173 --http-host-header localhost --allowed-mail you@example.com
```

Open the address it prints on the phone; only the given email address gets in,
with a code. Every start has a new address, so remove the old app from the home
screen and add it again. Links in the demo's emails point to `localhost` and do
not work on the phone.

### API

The HTTP API follows the conventions in [docs/api.md](docs/api.md): resources
under `/v1`, standard methods and status codes, RFC 9457 problem details for
errors. Login is passwordless: `POST /v1/login-codes` mails a 6-digit code,
`POST /v1/sessions` exchanges it for a session token (also set as an HttpOnly
cookie). The first login creates the account.

With `LOG_EMAILS=true` (set in `server/.env.example`) the server writes login
codes to the log instead of mailing them, which is what you want locally.
Settings:

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | Postgres connection, e.g. `postgres://user:pass@localhost:5432/partcycle` |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Address and port the server listens on |
| `SMTP_URL` | required | e.g. `smtps://user:pass@smtp.example.com:465` |
| `LOG_EMAILS` | `false` | Development only, instead of `SMTP_URL`: `true` writes emails, login codes included, to the log |
| `MAIL_FROM` | `PartCycle <noreply@localhost>` | Sender of outgoing email |
| `WEB_URL` | unset | Where the web app runs, e.g. `https://app.example.com`; links in emails ("remind me later") point there. If the API has another address (`api.example.com`), this is also the only one whose pages may call it from the browser. Unset: emails carry no links, and the web app must share the API's address |
| `ALLOWED_EMAILS` | unset | Only these email addresses, separated by commas, can sign in; e.g. for a closed test. Unset: everybody |
| `COOKIE_SECURE` | `true` | Set `false` only for local development over plain HTTP |
| `CLIENT_IP_HEADER` | unset | Behind a proxy: the header in which it passes the client's IP address, e.g. `X-Forwarded-For` (the last address counts). Limits how many login codes one client can request; use a header the proxy always sets itself, as clients could make it up otherwise |
| `SPOOL_DIR` | `<temp dir>/partcycle-spool` | Uploaded exports wait here for their background job. With several app machines, use a volume they share, or a bucket |
| `S3_BUCKET`, `S3_ENDPOINT`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` | unset | Exports wait in this bucket instead, on any storage with an S3 API. `SPOOL_DIR` then only holds the one being read. The endpoint is the address without the bucket, e.g. `https://<account>.r2.cloudflarestorage.com`. Let the bucket drop unfinished uploads after a few days, in case the app crashes during one |
| `S3_REGION` | `auto` | Only for providers with regions |
| `STRAVA_IMPORT_MAX_BYTES` | `1073741824` | Largest Strava export accepted (1 GiB) |
| `SPOOL_MAX_BYTES` | `10737418240` | How much may wait in `SPOOL_DIR` or the bucket altogether (10 GiB), in `SPOOL_DIR` with uploads in progress; beyond that, new exports are refused for the moment. For a folder, keep it below the size of the volume, and the volume apart from the database's |
| `UPLOAD_MEMORY_MAX_BYTES` | `536870912` | Memory that uploads of FIT, GPX and TCX files may take altogether per machine (512 MiB); beyond that, new ones wait |
| `JOB_STOP_TIMEOUT_SECS` | `15` | On shutdown, how long running background jobs get to finish before they are cancelled and handed out again. Keep it a few seconds below your platform's kill timeout |
| `REMINDER_CHECK_SECS` | `3600` | How often service rules are checked for due reminders. Only lower it for tests |
| `IDLE_EXIT_SECS` | unset | Ends the app after this many seconds without successful requests and without jobs, for platforms that start it again with the next request. Reminders and syncs only run while the app does, so wake it regularly |
| `IMPORT_WORKERS` | `2` | Exports read at the same time per machine; each uses all cores |
| `TOKEN_ENCRYPTION_KEY` | unset | 32 random bytes as hex (`openssl rand -hex 32`); seals linked accounts' tokens. Needed for Intervals.icu linking |
| `INTERVALS_CLIENT_ID`, `INTERVALS_CLIENT_SECRET`, `INTERVALS_REDIRECT_URI` | unset | Your OAuth app at Intervals.icu (apply at `intervals.icu/oauth/apply`); the redirect URI is `https://<web app>/integrations/intervals/callback` |
| `INTERVALS_ALLOW_API_KEY` | `false` | Let users link with their personal Intervals.icu API key. Intervals' API terms allow that for personal use only, so enable it on a self-hosted server, not a shared one |
| `INTERVALS_WEBHOOK_SECRET` | unset | The webhook secret from your Intervals.icu app page; set the app's webhook URL to `https://<server>/v1/webhooks/intervals`. Without it, rides arrive with the six-hourly sync or when the user asks |
| `INTERVALS_BASE_URL` | `https://intervals.icu` | Only for tests against a fake |

All outgoing TLS (Postgres, SMTP, S3, Intervals.icu) uses rustls with the
aws-lc-rs provider, which offers the post-quantum hybrid key exchange
X25519MLKEM768 first; CI fails if `ring` comes back into the build.

Background jobs run in the app itself on [River](https://riverqueue.com)
(`riverqueue`): jobs live in Postgres next to the data, and River creates its
own tables at startup. Jobs must be safe to run again: one that was running
when the app crashed is retried. Notifications to users (email now, push
later) go through `notifications`: created in the transaction that causes
them, delivered by one job per channel that sends at most once.

Tests need a Postgres the test user can create databases in; each test gets its
own database via `#[sqlx::test]`:

```sh
cd server
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test
```

## Hosting

The hosted version runs in two parts: the web app as static files on Cloudflare
Workers (`web/wrangler.jsonc`) at `app.partcycle.app`, the API on Fly.io
(`server/fly.toml`) at `api.partcycle.app`, with its database at Neon. Both
addresses share a domain, so the session cookie works between them.

Merging to `main` does not change the hosted version. To bring `main` online,
publish a [release](https://github.com/partcycle-app/partcycle/releases/new) with
a new tag such as `v0.2.0` ("Generate release notes" lists the pull requests
since the last one). `.github/workflows/deploy.yml` then runs CI once more for
that commit and deploys it if it passes. Pre-releases are not deployed. For an
urgent fix, "Run workflow" on the workflow's page deploys `main` without a
release.

The workflow needs the GitHub environment `production`, open to the branch `main`
and to tags `v*`, with the secrets `FLY_API_TOKEN` and `CLOUDFLARE_API_TOKEN`;
the API's own secrets are set in Fly.

The API is deployed blue-green: the new version starts next to the old one and
takes over once it is healthy. Both then use the same database for a moment, so
a migration must leave the version that is online working, which can be many pull
requests behind `main`: add first, and remove or rename only in a later release,
once no running version uses the old form. Uploaded exports wait in
a bucket at Cloudflare R2, where either version finds them.

The API stops itself after five minutes without use, so that the database can
sleep as well. The next request starts it again, and the Worker calls it once an
hour for reminders and syncs.

For self-hosting, one address for both is simpler: serve `web/build` and pass
`/v1` on to the API.

## Layout

| Path | What |
| --- | --- |
| `server/` | Rust workspace for the backend |
| `server/crates/api` | HTTP API (axum), config, login, usage calculation, background jobs. A folder per area: endpoints in `http.rs`, SQL in `store.rs` |
| `server/crates/domain` | Maintenance rules: part, service and measurement kinds, when a service is due, when a part is worn. No queries, no HTTP |
| `server/crates/import` | Reading activity files (FIT, GPX, TCX) and Strava exports, without HTTP or database |
| `server/migrations` | SQL migrations (sqlx), embedded into the binary |
| `web/` | Web app (SvelteKit single-page app), see [web/README.md](web/README.md) |
| `docs/` | API conventions, OpenAPI description, design system |
| `design/` | Design tokens (the source of the web app's CSS variables) and part icons |
| `Makefile`, `scripts/` | Local demo with example data |
| `compose.yaml` | Postgres for development, base for self-hosting |

## License

[AGPL-3.0-only](LICENSE). Contributions will require signing a CLA; details
follow before the first external contribution is accepted.
