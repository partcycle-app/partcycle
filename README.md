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
- **Wear forecasts** calibrated with real measurements (e.g. chain elongation),
  later weighted by weather and surface.
- **Several data sources** (FIT/GPX, Intervals.icu, Strava optional) and full data export.

Status: early skeleton, nothing usable yet.

## Development

Requirements: Rust (stable), Docker.

We track the latest stable releases: CI and `compose.yaml` run the newest
PostgreSQL major (currently 19). The minimum supported version for
self-hosting is **PostgreSQL 18** (the schema uses `uuidv7()`).

```sh
docker compose up -d db
cd server
cp .env.example .env
export $(cat .env | xargs)
cargo run -p api             # runs migrations, listens on :8080
curl localhost:8080/readyz
```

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
| `server/crates/api` | HTTP API (axum), config, usage calculation |
| `server/migrations` | SQL migrations (sqlx), embedded into the binary |
| `web/` | Web frontend (Svelte), not started yet |
| `compose.yaml` | Postgres for development, base for self-hosting |

## License

[AGPL-3.0-only](LICENSE). Contributions will require signing a CLA; details
follow before the first external contribution is accepted.
