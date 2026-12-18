# Changelog

All notable changes to `spatie-laravel-tags` will be documented in this file.

## 0.1.6 - 2026-12-18

- Require Package Tools 0.1.10 and Translatable 0.1.6 so Laravel Rust 0.4 retains both packages when nested alongside other providers.
- Identify Tags by its existing `Config` type without changing the public provider function signature.

## 0.1.5 - 2026-12-16

- Keep name assignment transactions off the caller's stack on Laravel Rust 0.4. Thanks to Mohamed Elkmeshi (@MElkmeshi).
- Test Laravel Rust 0.4 explicitly alongside 0.3 and the latest release.

## 0.1.4

- Support Laravel Rust 0.3's concrete transactions, connections and native drivers.
- Require package-tools 0.1.8 and Translatable 0.1.5 for Laravel Rust 0.3 integration.
- Refresh locked dependencies and check native backend selection in isolated consumers.

## 0.1.2 - 2026-12-03

- Allow Laravel Rust and package-tools releases below 1.0 while retaining the existing minimum versions.
- Add lowest/latest Laravel Rust compatibility checks and refresh the yanked pin-project-lite lockfile dependency.

## 0.1.1 - 2026-12-01

- Remove default SQLite and require driver-neutral Translatable 0.1.1; applications select their database driver explicitly.
- Add `database-sqlite`, `database-mysql` and `database-postgres` features, retaining the short feature names as aliases.
- Exercise native factories, custom tag model connections and hooks on PostgreSQL/MySQL, and check isolated consumer driver graphs.
- Document backend selection and upgrading without changing stored data or custom-model APIs.

## 0.1.0

- Register environment defaults through the optional package-tools `service_provider()`.
- Enforce pedantic Clippy checks, document public errors and separate tag models from locale operations.
- Rename the Cargo package to `spatie-laravel-tags`, keeping `spatie_tags` imports.
- Select custom native tag models, including extra translated fields, keys and named connections.
- Configure slugging and assignment layouts through typed config and environment defaults.
- Add batched name resolution, name attach/detach, type-scoped name sync and translated views.
- Add cross-namespace name filters and native owner-deletion cleanup.
- Real framework tag models, JSON translations, localized slug generation and schema migration.
- Transactional polymorphic assignment, scoped sync, composable filters and display ordering.
- CI authentication is optional for public Git dependencies.
