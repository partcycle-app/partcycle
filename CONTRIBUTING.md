# Contributing to PartCycle

Thanks for your interest. PartCycle is an early-stage project with a single
maintainer, so a few rules keep things manageable.

## Before you start

- **Bugs:** open an issue with the bug report form. Security problems never go
  into public issues; see [SECURITY.md](SECURITY.md).
- **Features and larger changes:** open an issue first and wait for a reply
  before writing code. The scope is deliberately small right now, and an
  unannounced pull request may not fit the plan.
- **Small fixes** (typos, docs, obvious bugs) can go straight to a pull request.

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Contributor License Agreement

Before a pull request can be merged, every author of its commits signs the
[Contributor License Agreement](CLA.md) once. On your first pull request a bot
posts a link; sign in there with your GitHub account and agree to the text. The
bot is [cla-assistant.io](https://cla-assistant.io), a service hosted by SAP,
which stores your GitHub account and when you signed which version.

The check `license/cla` must be green before a merge. It looks at the authors of
the commits, so use an email address that belongs to your GitHub account, and be
the author yourself when a tool such as an AI assistant helped you.

Why a CLA: PartCycle is licensed under the AGPL. The CLA lets the maintainer
also use contributions under other terms, for example in paid features that fund
the project, and promises that your contribution stays available as open source.
You keep your copyright.

The repository is public. The name and email address in your commits are visible
to everyone and stay in the version history permanently, so choose them
accordingly. GitHub offers a
[noreply address](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address)
for commits.

## Development setup

The [README](README.md#development) explains how to run the app locally,
[web/README.md](web/README.md) the commands and conventions of the web app.
Changes to the API follow [docs/api.md](docs/api.md).

## Pull requests

- Branch from `main`; `main` only changes through pull requests.
- Keep a pull request to one topic. Several small pull requests beat one big one.
- Write the title in the imperative, like a commit subject: "Add GPX import",
  not "Added GPX import", "GPX import" or "feat: add GPX import". Bug fixes
  start with "Fix". Keep it under 72 characters, without a full stop. Pull
  requests are squash-merged, so the title becomes the commit message on `main`.
- Describe what changes and why. Link the issue it closes (`Closes #12`).
- CI must be green. These commands cover most of it locally; the server tests
  need a database, see [Server tests](#server-tests):

  ```sh
  cd server
  cargo fmt --all --check
  cargo clippy --all-targets --locked
  cargo test --locked

  cd ../web
  pnpm wasm && pnpm lint && pnpm check && pnpm test
  ```

- If you change the API, regenerate `docs/openapi.json` with
  `UPDATE_OPENAPI=1 cargo test --test openapi` in `server/` (a test fails when
  it is out of date), then run `pnpm api:types` in `web/`.
- New behaviour needs tests. Database code is tested against a real
  PostgreSQL, not mocks. CI also runs the
  [end-to-end tests](web/README.md#end-to-end-tests).
- Data from others, such as catalog entries, service intervals or test results,
  needs its source in the pull request and a license or permission that lets the
  project publish it.

## Server tests

Tests need a Postgres the test user can create databases in; each test gets its
own database via `#[sqlx::test]`:

```sh
cd server
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test
```

Emails have snapshots in `server/crates/api/tests/snapshots`, the HTML versions
as files to open in a browser. After changing one on purpose, accept the new
snapshots with `cargo insta review` or by running
`INSTA_UPDATE=always cargo test --test emails`.

## Database migrations

Schema changes are new files in `server/migrations`; never edit a migration
that is already on `main`.

When the hosted version is updated, the old and the new server use the same
database for a moment. So a migration must leave the version that is online
working, which can be many pull requests behind `main`: add first, and remove
or rename only in a later release, once no running version uses the old form.

The server refuses to read a value it does not know from a fixed vocabulary, such
as a new component type or subtype. So such a value takes two releases: first the
code that knows it, then the migration that puts it into the database.

## Background jobs and notifications

Background jobs run in the app itself on [River](https://riverqueue.com)
(`riverqueue`): jobs live in Postgres next to the data, and River creates its
own tables at startup. Jobs must be safe to run again: one that was running
when the app crashed is retried. Notifications to users (email now, push
later) go through `notifications`: created in the transaction that causes
them, delivered by one job per channel that sends at most once.

## TLS

All outgoing TLS (Postgres, SMTP, S3, Intervals.icu) uses rustls with the
aws-lc-rs provider, which offers the post-quantum hybrid key exchange
X25519MLKEM768 first; CI fails if `ring` comes back into the build.

## Style

- Code, comments, commit messages and docs are in English.
- Rust: settings in `server/rustfmt.toml`; clippy warnings fail CI. Web:
  Prettier and ESLint, see [web/README.md](web/README.md).
- Prefer clear names and small functions over comments that explain clever code.

## License

PartCycle is licensed under [AGPL-3.0-only](LICENSE). The rights you grant for
your contributions are described in the [CLA](CLA.md).
