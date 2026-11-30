---
title: Installation
weight: 3
---

Requires Rust 1.99+, `laravel-rust =0.1.0`, and authenticated Git access to the private translatable package pinned in Cargo.toml. Registry publication is disabled.

```toml
[dependencies]
spatie-tags = { path = "../laravel-tags-rust" }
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

impl HasTags for Post {}
```

The morph string must equal the database's `taggable_type` value, including case and backslashes. Do not change it when renaming a Rust struct. Numeric `i64` keys and the default connection are supported. Use `Taggable::new(alias, id)` when no Rust model is available.

## Fresh schema

Add this file to your application's migration directory and register it with `db::migrations!`:

```rust,no_run
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await
}
```

The migration creates `tags` and `taggables` with timestamps, a unique pivot key, and cascading tag deletion. Do not run it against existing tables. Use your application's normal migration runner and backup policy; the package does not inspect or alter production data.
