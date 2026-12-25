# Contributing

The [README](README.md#development) explains how to run the app locally,
[web/README.md](web/README.md) the commands and conventions of the web app.
Changes to the API follow [docs/api.md](docs/api.md).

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

When the hosted version is updated, the old and the new server use the same
database for a moment. So a migration must leave the version that is online working, which
can be many pull requests behind `main`: add first, and remove or rename only in
a later release, once no running version uses the old form.

The server refuses to read a value it does not know from a fixed vocabulary, such
as a new component type. So such a value takes two releases: first the code that
knows it, then the migration that puts it into the database.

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
