# Deployment of the hosted version

How `app.partcycle.app` is run and updated, for its maintainers. To run
PartCycle yourself, see [self-hosting.md](self-hosting.md).

## Parts

| Part | Where | Configuration |
| --- | --- | --- |
| Web app, static files | Cloudflare Workers, `app.partcycle.app` | `web/wrangler.jsonc` |
| API | Fly.io, `api.partcycle.app` | `server/fly.toml` |
| Database | Neon | |
| Uploaded Strava exports | Cloudflare R2 | |
| Backups of the database | Cloudflare R2, bucket `partcycle-backups` | `web/backup/`, `.github/workflows/backup.yml` |

Both addresses share a domain, so the session cookie works between them.

## Releases

Merging to `main` does not change the hosted version. To bring `main` online,
publish a [release](https://github.com/partcycle-app/partcycle/releases/new) with
a new tag such as `v0.2.0` ("Generate release notes" lists the pull requests
since the last one). `.github/workflows/deploy.yml` then runs CI once more for
that commit, builds the API's image at the same time and deploys both apps if CI
passes. Pre-releases are not deployed. For an
urgent fix, "Run workflow" on the workflow's page deploys `main` without a
release.

The workflow needs the GitHub environment `production`, open to the branch `main`
and to tags `v*`, with the secrets `FLY_API_TOKEN` and `CLOUDFLARE_API_TOKEN`.
The API's own secrets are set in Fly; `server/fly.toml` lists them.

## Updates without downtime

The API is deployed blue-green: the new version starts next to the old one and
takes over once it is healthy. Both then use the same database for a moment, so
migrations must follow the [rule in
CONTRIBUTING.md](../CONTRIBUTING.md#database-migrations). Uploaded exports wait in
the bucket, where either version finds them.

## Sleeping when idle

The API stops itself after five minutes without use, so that the database can
sleep as well. The next request starts it again, and the Worker (`web/worker/`)
calls it once an hour for reminders and syncs.

## Alerts

The hourly call goes to `/readyz`, which also asks the database. If three tries
within a few minutes fail, the Worker sends an email, and again every hour until
the API answers. The Worker `partcycle-backup` sends one when a backup fails. Failed
deployments are reported by GitHub.

The address is the secret `ALERT_EMAIL` of each of the two Workers; it must be a
verified destination address of Cloudflare's Email Routing. Without it, failures
only show up in the Worker's log.

## Logs and traces

The API's logs, failed requests and jobs included, are in `fly logs`. It also sends
them, and how long each request and job took, to [Axiom](https://axiom.co) (EU). Alerts
on errors are monitors there. Three Fly secrets turn it on; without the first one
nothing is sent:

- `OTEL_EXPORTER_OTLP_ENDPOINT`: `https://eu-central-1.aws.edge.axiom.co`
- `OTEL_EXPORTER_OTLP_LOGS_HEADERS`:
  `Authorization=Bearer <token>,X-Axiom-Dataset=<dataset for logs>`
- `OTEL_EXPORTER_OTLP_TRACES_HEADERS`: the same with the dataset for traces; Axiom wants
  them apart.

The token may only send data to these two datasets. The app speaks plain
[OpenTelemetry](https://opentelemetry.io) (OTLP over HTTP), so another provider only
needs other values.

Personal data stays out (`server/crates/api/src/telemetry.rs`): requests are named by
their route, and events that need an email or IP address have the target `PRIVATE`,
which only goes to `fly logs`.

### Errors in the browser

The web app reports its own errors to the API (`POST /v1/client-errors`), which logs them
as warnings with the text `error in the web app`. So they are in the same dataset:

```kusto
['partcycle-api-logs'] | where body == "error in the web app"
```

They hold the error's name, message and stack, the page as a route without ids, the
version of the app and the browser (`User-Agent`), but not who the user is. The web app
removes queries of addresses, email addresses and quoted JSON
(`web/src/lib/shared/client-errors.ts`). The API takes at most 30 reports an hour from a client
and 300 altogether (`server/crates/api/src/client_errors.rs`). An app that does not even
start reports nothing.

The code in the stack is minified. To read it, check out the version it names and build it
again; the files get the same names, each with a source map next to it:

```sh
VITE_API_URL=https://api.partcycle.app pnpm exec vite build --sourcemap hidden
```

## Going back to an earlier version

When a release breaks something, first bring the last good version back, then fix it
on `main`:

1. API: `fly releases --image -a partcycle-api` lists the images. Deploy the last good
   one from `server/`: `fly deploy --ha=false --image <image>`.
2. Web app: `pnpm exec wrangler rollback` in `web/`, or "Rollback" under Deployments
   of the Worker `partcycle-web`.

The database stays as it is. That works because every migration can live with the
version before it (the [rule in
CONTRIBUTING.md](../CONTRIBUTING.md#database-migrations)). For going back several
versions, look at the migrations in between first.

## Backups

Every night, the dump of the database goes to the private bucket `partcycle-backups`
in the EU, outside of Neon. Before that, it is restored into an empty database to
prove that it works. The bucket has two rules: a lifecycle rule deletes dumps after 30
days, and a lock keeps them for the first 14, so that not even whoever takes over the
backup can delete or overwrite them.

This is moving from GitHub to Cloudflare. Both run until the new one has proven itself.

### On Cloudflare

The Worker `partcycle-backup` (`web/backup/`) starts a container in the EU that dumps,
checks and uploads the database. It tries three times, ten minutes apart, and then sends
an [email](#alerts). Every run is listed in the Cloudflare dashboard under Workflows,
`partcycle-backup`, where "Trigger" also starts one by hand. The messages of
`pg_dump` and `pg_restore` are in the logs of the container.

To set it up:

1. Book the Workers Paid plan; containers need it.
2. Let the token behind the GitHub secret `CLOUDFLARE_API_TOKEN` also edit Containers
   (account permission "Containers: Edit"). It must be allowed to create Workers.
3. Set the variable `CLOUDFLARE_BACKUP` to `true` in the repository's Actions settings.
   From then on, every [release](#releases) also deploys the backup.
4. After the first deployment, set two secrets of the Worker `partcycle-backup`:

   | Secret | Value |
   | --- | --- |
   | `DATABASE_URL` | Neon's direct address (not `-pooler`) of the database `partcycle` with a role that can only read: `postgresql://backup:<password>@<host>/partcycle` |
   | `ALERT_EMAIL` | Who hears about a failed backup, see [Alerts](#alerts) |

5. Start a run by hand and look for the new file in the bucket.

The role for `DATABASE_URL`:

```sql
CREATE ROLE backup LOGIN PASSWORD '...' IN ROLE pg_read_all_data;
```

### On GitHub

`.github/workflows/backup.yml` does the same on a GitHub runner. GitHub sends an email
when a run fails. It also pauses scheduled workflows of a public repository after 60 days
without activity, and announces that by email.

The workflow needs these secrets in the GitHub environment `production`:

| Secret | Value |
| --- | --- |
| `BACKUP_DATABASE_URL` | Neon's direct address (not `-pooler`) of the database `partcycle` with a role that can only read: `postgresql://backup:<password>@<host>/partcycle` |
| `BACKUP_S3_ENDPOINT` | The S3 endpoint for buckets in the EU, without the bucket's name: `https://<account>.eu.r2.cloudflarestorage.com` |
| `BACKUP_S3_ACCESS_KEY_ID`, `BACKUP_S3_SECRET_ACCESS_KEY` | A token that can read and write objects in this bucket only |

The role is the same as above.

### Restoring

For a mistake, Neon's own history (7 days) and daily snapshots (30 days) are
quicker. This is for when Neon itself or the project there is gone:

1. Download the dump from the bucket.
2. Create a new, empty database on PostgreSQL 19 or newer, at Neon or elsewhere.
   Leave the old one as it is, if there still is one.
3. Restore into it as the role that the API uses, with `pg_restore` 19 or newer:

   ```sh
   pg_restore --no-owner --exit-on-error --dbname "$NEW_DATABASE_URL" partcycle-....dump
   ```

4. Set the API's `DATABASE_URL` in Fly to the new database, which restarts it.
5. Check the app before deleting anything old.

After any restore, also from Neon's snapshots, delete the accounts again that were
deleted since the backup was made. The log names them for 30 days, as long as the
backups are kept:

```kusto
['partcycle-api-logs'] | where body == "account deleted"
```

Whatever was entered after the dump is lost.
