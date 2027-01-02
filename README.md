# PartCycle

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/partcycle-logo-dark-bg.svg">
  <img src="docs/images/partcycle-logo-light-bg.svg" alt="" height="64">
</picture>

An open-source tracker for bicycle components: mounting, distance, hours,
maintenance and wear. Built for people who wrench on their own bikes and care
about owning their data.

What sets it apart:

- **Nested and rotating components.** A wheelset with tires, cassette and rotors
  moves between bikes as one unit; chains rotate on a bike. Mileage follows the
  mount tree over time.
- **Usage computed on read.** Distance and hours are never stored on a component.
  They are derived from activities and mount intervals, so late imports and
  corrected mounts are right immediately.
- **Service reminders** by distance, riding time or calendar time, per part. The
  interval is the manufacturer's, our rough guide or your own. Reminders arrive
  by email and can be snoozed, or pushed back after an inspection.
- **Measured wear.** Chain elongation, tread, pad and rotor thickness are
  recorded over time and compared with a wear limit, which has the same three
  sources.
- **Made for waxed chains.** Each waxing knows its wax, the distance it lasted
  and how the chain was before. "Sounds dry" makes the next one due at once.
- **A parts catalog** with common chains, tires, waxes and sealants. Where the
  manufacturer publishes an interval or wear limit, it comes with its source.
- **Several data sources.** FIT, GPX and TCX files, Intervals.icu, and the
  history from a Strava bulk export, which your browser reads on your device
  where it can. Only a slim summary of each ride is kept, no tracks.
- **Your data stays yours.** Export everything as JSON and CSV, or delete the
  account with everything in it, at any time.

Planned: wear forecasts calibrated with those measurements and later weighted
by weather and surface, and waxing intervals refined by how the chain was.

## Status

In closed alpha: a hosted version runs at `app.partcycle.app` for invited
testers. Much is still changing, so expect that if you run it yourself.

The web app runs on phones and computers and can be installed on the home
screen. It covers setting up bikes and parts with their reminders, the garage
with due services, the stock of spare parts, logging services and measurements,
the wear curve of a part, swapping parts, and rides with what each one did to
the parts. Functions still to come, such as push notifications and browsing the
parts catalog, are marked "Coming soon" in the app.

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

The first `pnpm dev` takes some minutes, as it also compiles the web app's Rust
to WebAssembly.

The server's settings are listed in
[docs/self-hosting.md](docs/self-hosting.md#settings), the conventions of the
HTTP API in [docs/api.md](docs/api.md). How to run the tests, and what to know
before changing the server, is in [CONTRIBUTING.md](CONTRIBUTING.md).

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

## Self-hosting

PartCycle needs one server process and PostgreSQL; the web app is static files.
[docs/self-hosting.md](docs/self-hosting.md) explains the setup and all settings.

## Layout

| Path | What |
| --- | --- |
| `server/` | Rust workspace for the backend |
| `server/crates/api` | HTTP API (axum), config, login, usage calculation, background jobs. A folder per area: endpoints in `http.rs`, SQL in `store.rs` |
| `server/crates/domain` | Maintenance rules: part, service and measurement kinds, when a service is due, when a part is worn. No queries, no HTTP |
| `server/crates/import` | Reading activity files (FIT, GPX, TCX) and Strava exports, without HTTP or database |
| `server/migrations` | SQL migrations (sqlx), embedded into the binary |
| `web/` | Web app (SvelteKit single-page app), see [web/README.md](web/README.md) |
| `web/wasm` | The web app's Rust: reads Strava exports on the user's device with `server/crates/import`, compiled to WebAssembly |
| `docs/` | [Self-hosting](docs/self-hosting.md), [API conventions](docs/api.md) and OpenAPI description, [design system](docs/design-system.md), [deployment](docs/deployment.md) of the hosted version |
| `design/` | Design tokens (the source of the web app's CSS variables) and part icons |
| `Makefile`, `scripts/` | Local demo with example data; the database backup of the hosted version |
| `compose.yaml` | Postgres for development, base for self-hosting |

## License

[AGPL-3.0-only](LICENSE). Contributions need a signed
[Contributor License Agreement](CLA.md); see [CONTRIBUTING.md](CONTRIBUTING.md).
