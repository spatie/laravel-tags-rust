---
title: Testing
weight: 6
---

Run checks with Rust 1.99 or newer:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo package --locked --features database-sqlite
sh scripts/check-features
```

- Set `RUSTFLAGS=-D warnings` and `RUSTDOCFLAGS=-D warnings` in CI.
- Pedantic Clippy checks apply to the library, build script and tests.
- The toolchain file pins Rust 1.99.0.
- The README and all Markdown guides are discovered by build.rs and tested by rustdoc. Hidden `# ` lines prepare an application and database.
- The migration snippet compiles without running because the application's migration runner owns execution. Integration tests execute that runner.

- Tests use disposable SQLite databases and the published framework. No production connection or credentials are needed.
- Feature scenarios use `#[laravel::test]`, `refresh_database`, native database assertions and `event::fake`.
- Their owners are created through native `#[factory(Post)]` definitions with per-test attribute overrides.
- Database tests cover JSON/slugs, imported rows and morph identities, durable reloads, ordering, attach/detach, complete and type-scoped sync, invalid-write rollback, and composable any/all/without filters.
- Invalid-input assertions inspect typed package errors, rather than accepting any database failure.
- Custom-model tests select an extra translated field, a custom key and a named connection while the default connection points to an empty decoy database.
- Those tests load assignment table and morph defaults through the package-tools provider and override slugging in application configuration.
- Native join-row tests preserve an extra `pinned` option. Nested native creation rolls back the parent when a tag fails validation.
- Set `TEST_DATABASE_URL` to a disposable PostgreSQL or MySQL database and run `cargo test --locked --test features --test custom_models --no-default-features --features database-postgres` (or `database-mysql`). Native refresh creates isolated databases; the test account needs database-creation privileges. These tests retain custom model keys, connections, hooks and join-row fields on each engine.

CI retains stable Linux/macOS/Windows checks, an explicit Rust 1.99 job, dependency auditing, and archive verification. PostgreSQL 17 and MySQL 8.4 jobs execute feature and custom-model tests.

`scripts/check-features` checks an isolated consumer without this package's dev-dependencies. It rejects unsolicited native database drivers in the neutral graph, compiles each concrete backend and its short alias, and verifies that an application's PostgreSQL selection works without enabling a package feature. Laravel's database API requires a concrete driver for compilation, so the neutral case checks dependency selection rather than compilation. Ordinary tests use dev-only SQLite; docs.rs selects SQLite only for documentation builds.

Public dependency reads need no token. CI uses `SPATIE_GITHUB_TOKEN` only when the secret is configured. Do not put a token in Cargo.toml or Cargo.lock.

```sh
cargo install cargo-audit --locked
cargo audit
```

An audit needs access to the RustSec advisory database.
