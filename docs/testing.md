---
title: Testing
weight: 6
---

Run checks with Rust 1.99 or newer and authenticated access to the private translatable Git dependency:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo package --locked --list --allow-dirty
```

Set `RUSTFLAGS=-D warnings` and `RUSTDOCFLAGS=-D warnings` in CI. The toolchain file pins Rust 1.99.0. The README and all Markdown guides are discovered by build.rs and tested by rustdoc. Hidden `# ` lines prepare a real application and database. The migration snippet compiles without running because the application's migration runner owns execution; integration tests execute that runner.

The integration suite uses disposable SQLite databases and the published framework. It exercises JSON/slugs, imported rows and morph identities, durable reloads, ordering, attach/detach, complete and type-scoped sync, invalid-write rollback, and composable any/all/without filters. No production connection or credentials are needed. MySQL and PostgreSQL feature builds do not establish runtime behavior on those engines.

CI retains stable Linux/macOS/Windows checks, an explicit Rust 1.99 job, dependency auditing, and the package-file inventory. A private Git dependency cannot be normalized into a registry package, so archive verification is not a release check for this unpublished crate. Nothing runs `cargo publish`.

To run CI, configure the repository secret `SPATIE_GITHUB_TOKEN` with read access to `spatie/laravel-translatable-rust`. The default repository token cannot read another private repository. Do not put a token in Cargo.toml or Cargo.lock.

```sh
cargo install cargo-audit --locked
cargo audit
```

An audit needs access to the RustSec advisory database.
