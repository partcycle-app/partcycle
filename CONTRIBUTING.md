# Contributing to Flint

Thanks for your interest. Flint is an early-stage project with a single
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
[Contributor License Agreement](CLA.md) once. A bot asks you on your first pull
request; you sign by following its instructions in a comment.

Why a CLA: Flint is licensed under the AGPL, and some hosted features may be
offered under other terms. The CLA lets the maintainer do that while promising
that your contribution stays available as open source.

## Development setup

See the [README](README.md#development) for requirements, running the server
and running the tests. In short:

```sh
docker compose up -d db
cd server
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test
```

## Pull requests

- Branch from `main`; `main` only changes through pull requests.
- Keep a pull request to one topic. Several small pull requests beat one big one.
- Write the title in the imperative, like a commit subject: "Add GPX import",
  not "Added GPX import" or "GPX import". Pull requests are squash-merged, so
  the title becomes the commit message on `main`.
- Describe what changes and why. Link the issue it closes (`Closes #12`).
- CI must be green. Locally, the same checks are:

  ```sh
  cd server
  cargo fmt --all --check
  cargo clippy --all-targets --locked
  cargo test --locked
  ```

- If you change the API, follow [docs/api.md](docs/api.md) and regenerate
  `docs/openapi.json` with `UPDATE_OPENAPI=1 cargo test --test openapi` in
  `server/` (a test fails when it is out of date).
- New behaviour needs tests. Database code is tested against a real
  PostgreSQL with `#[sqlx::test]`, not mocks.
- Schema changes are new files in `server/migrations`; never edit a migration
  that is already on `main`.

## Style

- Code, comments, commit messages and docs are in English.
- `rustfmt` settings live in `server/rustfmt.toml`; clippy warnings fail CI.
- Prefer clear names and small functions over comments that explain clever code.

## License

By contributing you agree that your contribution is licensed as described in
the [CLA](CLA.md), and the project as a whole is licensed under
[AGPL-3.0-only](LICENSE).
