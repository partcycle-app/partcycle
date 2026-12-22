# flint

> *flint* is a codename. The final product name is not settled yet.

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

In development, no release yet. Until the first one, database migrations may
still change, so an update can require a fresh database.

The web app covers sign-in, setting up a bike, the garage with due services,
bike and part pages, logging services, swapping parts, and rides with file and
Strava import. Linking Intervals.icu works through the API only so far.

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

Then start the web app in a second terminal and open <http://localhost:5173>:

```sh
cd web
pnpm install
pnpm dev                     # proxies /v1 to the API on :8080
```

### API

The HTTP API follows the conventions in [docs/api.md](docs/api.md): resources
under `/v1`, standard methods and status codes, RFC 9457 problem details for
errors. Login is passwordless: `POST /v1/login-codes` mails a 6-digit code,
`POST /v1/sessions` exchanges it for a session token (also set as an HttpOnly
cookie). The first login creates the account.

Without `SMTP_URL` the server writes login codes to the log instead of mailing
them, which is what you want locally. Settings:

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | Postgres connection, e.g. `postgres://user:pass@localhost:5432/flint` |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Address and port the server listens on |
| `SMTP_URL` | unset | e.g. `smtps://user:pass@smtp.example.com:465` |
| `MAIL_FROM` | `Flint <noreply@localhost>` | Sender of outgoing email |
| `WEB_URL` | unset | Where the web app runs, e.g. `https://app.example.com`; links in emails ("remind me later") point there. Unset: emails carry no links |
| `COOKIE_SECURE` | `true` | Set `false` only for local development over plain HTTP |
| `SPOOL_DIR` | `<temp dir>/flint-spool` | Uploaded exports wait here for their background job. With several app machines, a volume they share |
| `STRAVA_IMPORT_MAX_BYTES` | `4294967296` | Largest Strava export accepted (4 GiB) |
| `JOB_STOP_TIMEOUT_SECS` | `15` | On shutdown, how long running background jobs get to finish before they are cancelled and handed out again. Keep it a few seconds below your platform's kill timeout |
| `REMINDER_CHECK_SECS` | `3600` | How often service rules are checked for due reminders. Only lower it for tests |
| `IMPORT_WORKERS` | `2` | Exports read at the same time per machine; each uses all cores |
| `TOKEN_ENCRYPTION_KEY` | unset | 32 random bytes as hex (`openssl rand -hex 32`); seals linked accounts' tokens. Needed for Intervals.icu linking |
| `INTERVALS_CLIENT_ID`, `INTERVALS_CLIENT_SECRET`, `INTERVALS_REDIRECT_URI` | unset | Your OAuth app at Intervals.icu (apply at `intervals.icu/oauth/apply`); the redirect URI is the web app page that finishes linking |
| `INTERVALS_ALLOW_API_KEY` | `false` | Let users link with their personal Intervals.icu API key. Intervals' API terms allow that for personal use only, so enable it on a self-hosted server, not a shared one |
| `INTERVALS_WEBHOOK_SECRET` | unset | The webhook secret from your Intervals.icu app page; set the app's webhook URL to `https://<server>/v1/webhooks/intervals`. Without it, rides arrive with the six-hourly sync or when the user asks |
| `INTERVALS_BASE_URL` | `https://intervals.icu` | Only for tests against a fake |

All outgoing TLS (Postgres, SMTP, Intervals.icu) uses rustls with the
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

## Layout

| Path | What |
| --- | --- |
| `server/` | Rust workspace for the backend |
| `server/crates/api` | HTTP API (axum), config, login, usage calculation, background jobs |
| `server/crates/import` | Reading activity files (FIT, GPX, TCX) and Strava exports, without HTTP or database |
| `server/migrations` | SQL migrations (sqlx), embedded into the binary |
| `web/` | Web app (SvelteKit single-page app), see [web/README.md](web/README.md) |
| `docs/` | API conventions, OpenAPI description, design system |
| `design/tokens` | Design tokens, the source of the web app's CSS variables |
| `compose.yaml` | Postgres for development, base for self-hosting |

## License

[AGPL-3.0-only](LICENSE). Contributions will require signing a CLA; details
follow before the first external contribution is accepted.
