---
title: Installation
weight: 3
---

Requires Rust 1.99+ and `laravel-rust =0.1.0`. Cargo fetches the public Translatable dependency at the revision pinned in Cargo.toml. Registry publication is disabled.

```toml
[dependencies]
spatie-laravel-tags = { path = "../laravel-tags-rust" }
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
serde = { version = "1", features = ["derive"] }
```

SQLite is the default feature. `mysql` and `postgres` enable the framework's other drivers. Use `default-features = false` when selecting another driver. The current translatable dependency also enables SQLite transitively.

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

Bulk deletes and writes that suppress model events bypass the listener. Clean up their assignments explicitly in the same transaction. No package provider, jobs, commands, storage disks or facade registration is needed.

## Configuration

Defaults work without registration. To change them, install the typed section in `with_config`:

```rust
use spatie_tags::Config;

laravel::Application::configure()
    .with_config(|config, env| {
        let mut tags = Config::from_env(env);
        tags.slugger = |name, _locale| name.to_lowercase().replace(' ', "_");
        config.set(tags);
    });
```

- `TAGS_TABLE` selects the assignment table, defaulting to `taggables`.
- `TAGS_MORPH_NAME` selects the owner-column prefix, defaulting to `taggable`.
- `Config::slugger` receives the name and locale. Its default transliterates to lowercase ASCII.
- Select model types through `HasTags::Tag` and native typed relations, not environment strings.

Choose the same assignment layout in your migrations and native relations. Changing configuration does not rename existing tables or columns. Keep the application's migration wrapper explicit; package setup does not execute migrations.

## Fresh schema

Add this file to your application's migration directory and register it with `db::migrations!`:

```rust,no_run
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await
}
```

The migration creates `tags` and `taggables` with timestamps, a unique pivot key, and cascading tag deletion. Do not run it against existing tables. Use your application's normal migration runner and backup policy; the package does not inspect or alter production data.
