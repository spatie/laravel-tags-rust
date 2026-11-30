# Add tags to your models

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-tags-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-tags-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](https://github.com/spatie/laravel-tags-rust/blob/main/LICENSE.md)

Store translated tags, generate localized slugs, and assign them to different model types. Filter models by tags and control the display order with real framework queries and transactions.

This repository is private. `publish = false` prevents registry publication.

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-tags.jpg" alt="Support Spatie's open source work" width="419px" />](https://spatie.be/github-ad-click/laravel-tags)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.99+, a C compiler for SQLite, and access to the private translatable dependency. Use a path dependency from a neighboring application:

```toml
[dependencies]
spatie-tags = { path = "../laravel-tags-rust" }
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
```

## Usage

```rust
# mod support { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/support.rs")); }
# #[tokio::main]
# async fn main() -> laravel::Result<()> {
# let app = support::application();
# app.scope(async || -> laravel::Result<()> {
# support::migrate().await?;
# let post = support::Post::create().title("A post about Rust").await?;
use spatie_tags::{HasTags, Tags};

let tags = Tags::new("en")?;
post.taggable().sync_names(&tags, &["rust", "web development"], None).await?;

let attached = post.taggable().tags().get().await?;
assert_eq!(attached[0].name.0["en"], "rust");
# Ok(()) }).await
# }
```

Implement `HasTags` on your framework model and run operations inside a request, command, or `Application::scope`. For a fresh database, call `spatie_tags::migrate(tx)` from a framework migration. Existing `tags` and `taggables` tables need no conversion. Preserve stored morph aliases explicitly on your models.

See [setup](docs/installation-and-setup.md), [tag operations and query filters](docs/usage.md), and [database contracts](docs/database.md).

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

See [all quality checks](https://github.com/spatie/laravel-tags-rust/blob/main/docs/testing.md). The README and Markdown guides are tested by rustdoc, including setup on hidden `# ` lines.

## Changelog

See [CHANGELOG.md](https://github.com/spatie/laravel-tags-rust/blob/main/CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](https://github.com/spatie/laravel-tags-rust/blob/main/CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](https://github.com/spatie/laravel-tags-rust/blob/main/SECURITY.md).

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-tags-rust/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](https://github.com/spatie/laravel-tags-rust/blob/main/LICENSE.md).
