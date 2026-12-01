# Changelog

All notable changes to `spatie-laravel-tags` will be documented in this file.

## Unreleased

- Register environment defaults through the optional package-tools `service_provider()`.
- Enforce pedantic Clippy checks, document public errors and separate tag models from locale operations.
- Rename the Cargo package to `spatie-laravel-tags`, keeping `spatie_tags` imports.
- Select custom native tag models, including extra translated fields, keys and named connections.
- Configure slugging and assignment layouts through typed config and environment defaults.
- Add batched name resolution, name attach/detach, type-scoped name sync and translated views.
- Add cross-namespace name filters and native owner-deletion cleanup.
- Real framework tag models, JSON translations, localized slug generation and schema migration.
- Transactional polymorphic assignment, scoped sync, composable filters and display ordering.
- Registry publication remains disabled; CI authentication is optional for public Git dependencies.
