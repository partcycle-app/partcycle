# Self-hosting

PartCycle is in alpha and much is still changing, so back up the database before
you update.

You need:

- **PostgreSQL 19** or newer. The server refuses to start on anything older.
- **The server**, one process. It runs its migrations at startup and keeps
  background jobs in Postgres, so it needs no separate queue.
- **The web app**, static files for any web server.
- **An SMTP server**, as people sign in with a code sent by email.
- **A proxy with HTTPS** in front of it all.

## Setup

[`compose.yaml`](../compose.yaml) runs Postgres and the server, set up for
development. For self-hosting, change this before the first start:

- Set `POSTGRES_PASSWORD` in the environment or an `.env` file next to it.
- In the `api` service, replace `LOG_EMAILS` with `SMTP_URL` and `MAIL_FROM`, and
  remove `COOKIE_SECURE`.
- Add `WEB_URL` with the address of the web app, and `CLIENT_IP_HEADER` with the
  header your proxy sets.

```sh
docker compose up -d --build
```

The API then listens on `localhost:8080`. Build the web app (requirements in
[web/README.md](../web/README.md)):

```sh
cd web
pnpm install
pnpm build
```

Use one address for both: let the proxy serve `web/build` and pass `/v1` on to
the API. Paths without a file must get `index.html`. The build also writes
`build/_headers` with the security headers in Cloudflare's format; on other web
servers, set them by hand, and serve `.wasm` files as `application/wasm`.

The web app can also run at another address than the API. Build it with
`VITE_API_URL=https://api.example.com pnpm build` and set the server's `WEB_URL`
to the web app's address and `API_URL` to its own. Both must share a domain, or
the session cookie does not work between them.

The terms of service and the privacy policy on partcycle.app hold for the hosted
app only, so your build does not link to them. If others use your PartCycle, write
your own and build with their addresses in `VITE_TERMS_URL` and `VITE_PRIVACY_URL`;
the sign-in and the settings then link to them.

The first sign-in with an email address creates its account. `ALLOWED_EMAILS`
limits who can do that.

## Settings

Environment variables of the server:

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | Postgres connection, e.g. `postgres://user:pass@localhost:5432/partcycle` |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Address and port the server listens on |
| `SMTP_URL` | required | e.g. `smtps://user:pass@smtp.example.com:465` |
| `LOG_EMAILS` | `false` | Development only, instead of `SMTP_URL`: `true` writes emails, login codes included, to the log |
| `MAIL_FROM` | `PartCycle <noreply@localhost>` | Sender of outgoing email |
| `WEB_URL` | unset | Where the web app runs, e.g. `https://app.example.com`; links in emails ("remind me later") point there, and their logo is loaded from it. If the API has another address (`api.example.com`), this is also the only one whose pages may call it from the browser. Unset: emails carry no links and no logo, and the web app must share the API's address |
| `API_URL` | `WEB_URL` | The API's own address, e.g. `https://api.example.com`, if it is not the web app's. Mail apps call it when the user presses their unsubscribe button |
| `ALLOWED_EMAILS` | unset | Only these email addresses, separated by commas, can sign in; e.g. for a closed test. Unset: everybody |
| `COOKIE_SECURE` | `true` | Set `false` only for local development over plain HTTP |
| `CLIENT_IP_HEADER` | unset | Behind a proxy: the header in which it passes the client's IP address, e.g. `X-Forwarded-For` (the last address counts). Limits how many login codes one client can request; use a header the proxy always sets itself, as clients could make it up otherwise |
| `SPOOL_DIR` | `<temp dir>/partcycle-spool` | Uploaded exports wait here for their background job. With several app machines, use a volume they share, or a bucket |
| `S3_BUCKET`, `S3_ENDPOINT`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` | unset | Exports wait in this bucket instead, on any storage with an S3 API. `SPOOL_DIR` then only holds the one being read. The endpoint is the address without the bucket, e.g. `https://<account>.r2.cloudflarestorage.com`. Let the bucket drop unfinished uploads after a few days, in case the app crashes during one |
| `S3_REGION` | `auto` | Only for providers with regions |
| `STRAVA_IMPORT_MAX_BYTES` | `1073741824` | Largest Strava export accepted (1 GiB) |
| `SPOOL_MAX_BYTES` | `10737418240` | How much may wait in `SPOOL_DIR` or the bucket altogether (10 GiB), in `SPOOL_DIR` with uploads in progress; beyond that, new exports are refused for the moment. For a folder, keep it below the size of the volume, and the volume apart from the database's |
| `UPLOAD_MEMORY_MAX_BYTES` | `536870912` | Memory that uploads of FIT, GPX and TCX files may take altogether per machine (512 MiB); beyond that, new ones wait |
| `JOB_STOP_TIMEOUT_SECS` | `15` | On shutdown, how long background jobs and requests get to finish before they are cancelled. Jobs are handed out again, an upload has to be repeated. Keep it a few seconds below your platform's kill timeout |
| `REMINDER_CHECK_SECS` | `3600` | How often service rules are checked for due reminders. Only lower it for tests |
| `RUST_LOG` | `info` | What goes to the log, e.g. `warn` or `info,api=debug` |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | unset | Also sends logs and traces to this OpenTelemetry backend (OTLP over HTTP), e.g. `http://localhost:4318`. Unset: nothing is sent anywhere. What is sent holds no email addresses, IP addresses or names of rides, but ids of users. Errors in the web app are part of the logs, with the browser's `User-Agent` |
| `OTEL_EXPORTER_OTLP_HEADERS` | unset | Credentials for it, e.g. `Authorization=Bearer <token>`. If logs and traces need different ones: `OTEL_EXPORTER_OTLP_LOGS_HEADERS` and `OTEL_EXPORTER_OTLP_TRACES_HEADERS` |
| `IDLE_EXIT_SECS` | unset | Ends the app after this many seconds without successful requests and without jobs, for platforms that start it again with the next request. Reminders and syncs only run while the app does, so wake it regularly |
| `IMPORT_WORKERS` | `2` | Exports read at the same time per machine; each uses all cores |
| `TOKEN_ENCRYPTION_KEY` | unset | 32 random bytes as hex (`openssl rand -hex 32`); seals linked accounts' tokens. Needed for Intervals.icu linking |
| `INTERVALS_CLIENT_ID`, `INTERVALS_CLIENT_SECRET`, `INTERVALS_REDIRECT_URI` | unset | Your OAuth app at Intervals.icu (apply at `intervals.icu/oauth/apply`); the redirect URI is `https://<web app>/integrations/intervals/callback` |
| `INTERVALS_ALLOW_API_KEY` | `false` | Let users link with their personal Intervals.icu API key. Intervals' API terms allow that for personal use only, so enable it on a self-hosted server, not a shared one |
| `INTERVALS_WEBHOOK_SECRET` | unset | The webhook secret from your Intervals.icu app page; set the app's webhook URL to `https://<server>/v1/webhooks/intervals`. Without it, rides arrive with the six-hourly sync or when the user asks |
| `INTERVALS_BASE_URL` | `https://intervals.icu` | Only for tests against a fake |
