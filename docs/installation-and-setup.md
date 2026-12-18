---
title: Installation
weight: 3
---

- Requires Rust 1.99+ and `laravel-rust >=0.3.0, <1.0`.
- Cargo fetches Package Tools 0.1.10 and Translatable 0.1.6 or newer from crates.io, keeping both packages distinct when nested on Laravel Rust 0.4.
- Install version 0.1.6 from crates.io:

```toml
[dependencies]
spatie-laravel-tags = "0.1.6"
laravel = { package = "laravel-rust", version = ">=0.3.0, <1.0", default-features = false, features = ["database-sqlite"] }
serde = { version = "1", features = ["derive"] }
```

No database driver is enabled by default. The example selects SQLite in the application. You can instead select the package's `database-sqlite`, `database-mysql` or `database-postgres` feature. The existing `sqlite`, `mysql` and `postgres` names remain aliases. Translatable no longer pulls in SQLite transitively.

## Upgrading from 0.1.3

Laravel Rust 0.3 replaces `AnyTransaction` with `Transaction` and `AnyConnection` with `Connection`. Update migration wrappers and programmatic connection options to the native types. The stored schema and tagging API are unchanged.

## Upgrading from 0.1.0

Version 0.1.1 removes the default SQLite driver. Applications that relied on that default must select `database-sqlite` here or in their Laravel dependency. Existing explicit driver selections and custom tag model APIs are unchanged. No database migration or stored-data conversion is needed.

## Model identity

```rust
use laravel::model::model;
use spatie_tags::HasTags;

#[model(morph = "App\\Models\\Post")]
pub struct Post {
    pub id: i64,
    pub title: String,
}

impl HasTags for Post {
    type Tag = spatie_tags::Tag;
}
```

The morph string must equal the database's `taggable_type` value, including case and backslashes. Do not change it when renaming a Rust struct. Numeric `i64` keys are supported. Owners and tags must share a connection. A [custom tag model](custom-models.md) can select a named connection with `#[model(connection = "...")]`; assignment reads, writes, transactions and ordering follow that connection. Use `Taggable::new(alias, id)` when no Rust model is available.

Register owner-deletion cleanup in the application's native event configuration:

```rust
# mod support { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/support.rs")); }
# use support::Post;
laravel::Application::configure()
    .with_events(|events, _| spatie_tags::listen::<Post>(events));
```

Bulk deletes and writes that suppress model events bypass the listener. Clean up their assignments explicitly in the same transaction.

## Configuration

Default settings work without registration. Add the package-tools provider to read environment settings, then use `with_config` for application overrides:

```rust
use spatie_tags::Config;

let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::from_iter([("TAGS_TABLE", "labels")]))
    .with_providers(|providers| {
        providers.add(spatie_tags::service_provider());
    })
    .with_config(|config, _| {
        config.section_mut::<Config>().slugger =
            |name, _locale| name.to_lowercase().replace(' ', "_");
    })
    .create();
# let tags = app.config().section::<Config>();
# assert_eq!(tags.table, "labels");
# assert_eq!((tags.slugger)("Rust tips", "en"), "rust_tips");
```

- `TAGS_TABLE` selects the assignment table, defaulting to `taggables`.
- `TAGS_MORPH_NAME` selects the owner-column prefix, defaulting to `taggable`.
- `Config::slugger` receives the name and locale. Its default transliterates to lowercase ASCII.
- Select model types through `HasTags::Tag` and native typed relations, not environment strings.
- Application overrides run after provider defaults, regardless of builder call order.
- If you configure everything manually, use `Config::from_env(env)` in `with_config` without a provider.
- Choose the same assignment layout in your migrations and native relations.
- Changing configuration does not rename existing tables or columns.
- Keep the application's migration wrapper explicit. Registering the provider does not execute migrations.

## Fresh schema

Add this file to your application's migration directory and register it with `db::migrations!`:

```rust,no_run
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await
}
```

The migration creates `tags` and `taggables` with timestamps, a unique pivot key, and cascading tag deletion. Do not run it against existing tables. Use your application's normal migration runner and backup policy; the package does not inspect or alter production data.
