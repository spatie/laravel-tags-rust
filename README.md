# Add tags to your Rust models

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-tags-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-tags-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE.md)

Store translated tags and assign them to your models. Generate localized slugs, sync tags in a transaction, and filter model queries by tags and namespaces.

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

Here, `post` is an application model implementing `HasTags`.

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-tags-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-tags-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

All documentation is available [on our documentation site](https://spatie.be/docs/laravel-tags-rust/v1/introduction).

You can install the package with Cargo:

```sh
cargo add spatie-laravel-tags
```

Select a database driver in your Laravel dependency or enable `database-sqlite`, `database-mysql` or `database-postgres` here. No driver is enabled by default. See [installation](docs/installation-and-setup.md) when upgrading from 0.1.0.

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [Original package contributors](https://github.com/spatie/laravel-tags/graphs/contributors)
- [All Contributors](https://github.com/spatie/laravel-tags-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
