# Contributing

Issues and pull requests are welcome.

## The tests

The suite needs a PostgreSQL, 14 or later, whose user may create
databases: each test of `tests/` gets a database of its own from
`#[sqlx::test]`, installs the schema `magic_certifications` in it
(`schema::install`), and writes courses there. `tests/courses.rs` holds the
writes of the crate and of the database alike to what a published version
is: one that never changes, and a draft edited part by part, two editors at
once included; `tests/enrollments.rs`, a learner's enrollment,
attempts, the answers saved on one, claim and failure, the lessons seen,
and the enrollments in progress moved to a newer version;
`tests/certificates.rs`, the certificate, the registry and the staff's
search; `tests/coverage.rs`, the features a lesson covers, linked, copied to
the next draft, confirmed, each alone or all at once, and a version's
coverage; `tests/testkit.rs`, the fixtures of the `testkit` feature. A test
of a schema step installs the steps before it and writes its rows in SQL,
since the crate's functions read the newest schema.

```sh
docker run -d -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:18
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres
cargo test --all-features
```

The unit tests (`src/`) need no database: the checks of a version, at each
of their bounds, are tested there (`src/check.rs`), and the grade at each
of its boundaries (`src/grading.rs`). With the `utoipa`
feature, `src/openapi_tests.rs` holds the schemas to the contract an API
owes a stranger — every type and property described, every text, number
and list bounded, no object an editor sends open to fields it does not
declare, every alternative told apart by its kind — to the crate's own
bounds, every one of them, and to what the crate reads: what it reads
validates against the schemas, and what it refuses does not; no database
either. The README's Rust blocks are
doctests (`ReadmeDoctests` in `src/lib.rs`), so an example that no longer
compiles fails the suite. `cargo run --example course` creates and
publishes a course in the database at `DATABASE_URL`, and rolls it back.

## The Vue package

`vue/` is `magic_certifications_vue`, built with [pnpm](https://pnpm.io):

```sh
cd vue
pnpm install
pnpm format:check && pnpm lint && pnpm type-check && pnpm knip && pnpm test
pnpm check:pack
```

Its types (`vue/src/core/contract/types.ts`), its bounds
(`vue/src/core/contract/limits.ts`) and its codes
(`vue/src/core/contract/codes.ts`) are generated from the crate's, and its
fixtures (`vue/src/core/contract/fixtures/`) are what the crate serializes
of known values, by the unit tests of `src/contract_tests.rs`, which fail
when any is not what the crate makes; `UPDATE_CONTRACT=1 cargo test --lib
contract` writes them anew. Read the difference before committing it: the
package's type-check holds every fixture to its type, and its tests read
them — `fixtures/verdicts.ts` is a list of versions and what the crate
refuses of each, which `checkContent`, `checkPublishable` and
`publishFaults` refuse alike; `fixtures/edits.ts`, a draft, the edits made
of it and what the crate left or refused after each, which `applyEdit`
leaves and refuses alike; `fixtures/preview.ts`, a quiz drawn and graded
with no enrollment, as `drawQuestions` and `gradeAnswers` do.

## The public API

What a caller can name is listed in `public-api/all-features.txt`, and CI
fails when the crate's API is not that list. A change to the API is a
change to the list, made on purpose:

```sh
rustup toolchain install nightly-2026-10-10 --profile minimal
cargo install cargo-public-api --version 0.52.0 --locked
cargo +nightly-2026-10-10 public-api --all-features -s > public-api/all-features.txt
```

## The schema

`sql/postgres/<n>.sql` is the step to version `n` of the schema, every
table and column commented. A released step is never edited: a change is a
new step, `SCHEMA_VERSION` one more, and a line of the changelog.

## The README

`scripts/check-links.sh` checks every link the documents and the rustdoc
comments make into the repository, anchors included, against the tree, with
no network; it needs [lychee](https://lychee.cli.rs).

## What CI checks

`.github/workflows/ci.yml`, on every pull request and every push to main:

- **lint** — `cargo fmt --check`; `cargo clippy -D warnings`; the docs with
  `-D warnings`.
- **dependencies** — `cargo deny check` (advisories, licenses, sources and
  unmaintained crates anywhere in the graph; `deny.toml`); **unused** —
  `cargo machete`. A scheduled workflow (`advisories.yml`) runs the
  advisories check daily, on days nothing is pushed, and Dependabot proposes
  the new versions of the actions and the crates.
- **workflows** — zizmor over `.github/`: every action pinned to a commit,
  no token left behind by a checkout, no expression injected into a script.
- **test** — the suite, against PostgreSQL 14 and 18.
- **no-features** — clippy and the unit tests with no feature on, so that
  what a feature adds is never what the rest needs.
- **public-api** — the API against `public-api/`.
- **msrv** — the crate builds on Rust 1.88.
- **links** — every link into the repository resolves.
- **vue** — the Vue package formatted, linted, type-checked against the
  crate's fixtures, every export used (knip), tested, its tarball checked as
  npm and TypeScript read it, and its demo built.
- **package** — `cargo package`, the tarball built as crates.io will; and
  one version, Cargo.toml's and `vue/package.json`'s.
