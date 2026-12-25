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

Both addresses share a domain, so the session cookie works between them.

## Releases

Merging to `main` does not change the hosted version. To bring `main` online,
publish a [release](https://github.com/partcycle-app/partcycle/releases/new) with
a new tag such as `v0.2.0` ("Generate release notes" lists the pull requests
since the last one). `.github/workflows/deploy.yml` then runs CI once more for
that commit and deploys it if it passes. Pre-releases are not deployed. For an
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
