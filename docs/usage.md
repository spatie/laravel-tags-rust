---
title: Usage
weight: 4
---

## Names, slugs and translations

Each context has an explicit locale. Lookups match either the name or slug, without translation fallback, in an exact namespace. `None` selects untyped tags, not all namespaces.

```rust
# mod support { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/support.rs")); }
# #[tokio::main]
# async fn main() -> laravel::Result<()> {
# let app = support::application();
# app.scope(async || -> laravel::Result<()> {
# support::migrate().await?;
use spatie_tags::Tags;
use serde_json::json;

let en = Tags::new("en")?;
let mut tag = en.create(json!({"en":"Rust tips", "nl":"Rust advies"}), None).await?;
assert_eq!(tag.slug.0["en"], "rust-tips");
assert_eq!(en.find_or_create("rust-tips", None).await?.id, tag.id);

Tags::new("nl")?.rename(&mut tag, "Nieuwe tips").await?;
assert_eq!(tag.slug.0["nl"], "nieuwe-tips");
# Ok(()) }).await
# }
```

`find` returns `Option<Tag>` and never creates rows. `matching` returns a composable framework builder. `matching_any_type` searches every namespace. `containing` uses case-insensitive SQL LIKE; `%` and `_` remain wildcards. `Tags::types()` lists non-null namespaces.

`Tag` implements the re-exported `spatie_translatable::HasTranslations` trait. Its JSON fields can be read with that package's locale/fallback settings. For direct translation writes, edit a clone and pass the clone's name column to the original model's typed `update()` builder. The update hook regenerates slugs when names change. Bulk updates and raw SQL bypass hooks.

## Assign and filter

```rust
# mod support { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/support.rs")); }
# use support::Post;
# #[tokio::main]
# async fn main() -> laravel::Result<()> {
# let app = support::application();
# app.scope(async || -> laravel::Result<()> {
# support::migrate().await?;
# let post = Post::create().title("Rust on the web").await?;
use spatie_tags::{HasTags, TagQuery, Tags};

let tags = Tags::new("en")?;
let rust = tags.find_or_create("rust", None).await?;
post.taggable().attach(&[rust.id]).await?;
post.taggable().sync_names(&tags, &["rust", "web development"], None).await?;

let posts = Post::query()
    .with_all_tag_names(&tags, &["rust", "web-development"], None)
    .order_by("id")
    .get().await?;
assert_eq!(posts.len(), 1);
# Ok(()) }).await
# }
```

- `attach(ids)` keeps existing assignments; duplicate IDs are harmless.
- `sync(ids)` replaces the complete list, including typed tags. Empty input clears it.
- `sync_with_type(ids, type)` changes only that exact namespace and rejects mismatched IDs.
- `sync_names(context, names, type)` resolves names or slugs, deduplicates, and replaces the complete list in one transaction. Trim, lowercase or limit AI input in your application before calling it.
- `detach(ids)` and `detach_all()` remove assignments, never tag rows.
- `has_tag(id)` checks one saved assignment.
- `tags()` returns ordered `Builder<Tag>` so you can add type filters, counts and pagination.

Query extensions include `with_any_tags`, `with_all_tags`, `without_tags`, `with_any_tag_names`, `with_all_tag_names`, `without_tag_names`, and `with_any_tag_types`. Name filters run entirely in SQL and do not create missing tags. IDs may span namespaces. Name filters select an exact namespace; use ID filters after `matching_any_type` when needed.

Any-of empty input matches nothing. All-of empty input matches everything; without empty input excludes nothing. A missing required name makes an all-of filter match nothing. Filters return ordinary builders and compose with publication status, archived flags, counts and pagination without duplicating model rows.

## Order and deletion

`Tags::set_order(&ids)` assigns positions starting at one. Duplicate or missing IDs reject the operation. Unlisted tags retain their positions; tied positions use ID order. New tags append after the greatest existing position. Concurrent creators can receive the same position.

Deleting a tag cascades its assignments through the foreign key. A polymorphic owner has no corresponding foreign key. When deleting an owner, call `owner.taggable().detach_all().await?` and `owner.delete().await?` within the same `db::transaction`. A bulk owner delete bypasses per-model hooks, so clean up its pivots explicitly.
