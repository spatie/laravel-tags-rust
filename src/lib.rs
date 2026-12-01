#![doc = include_str!("../README.md")]

mod assignments;
mod config;
/// Native hooks and extension contract for custom tag models.
pub mod model;
mod query;
mod tag;
mod tags;

pub use assignments::{HasTags, Taggable, TranslatedTag, listen};
pub use config::{Config, service_provider};
pub use model::TagModel;
pub use query::TagQuery;
pub use spatie_translatable;
pub use tag::Tag;
pub use tags::Tags;

/// Create the `tags` and `taggables` tables inside a framework migration.
///
/// Run only for a fresh database. Existing tables need no conversion.
///
/// # Errors
/// Returns a database error if either table cannot be created, including when it exists.
pub async fn migrate(tx: &mut laravel::db::AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.json("name");
            table.json("slug");
            table.string("type").nullable();
            table.integer("order_column").nullable();
            table.timestamps();
        })
        .await?;
    migrate_assignments::<Tag>(tx).await
}

/// Create the configured assignment table for a native custom tag model.
///
/// Create the model's own table first, including any application-specific columns.
///
/// # Errors
/// Returns a database error if the assignment table or its constraints cannot be created.
pub async fn migrate_assignments<T: TagModel>(
    tx: &mut laravel::db::AnyTransaction<'_>,
) -> laravel::Result<()> {
    let config = Config::current();
    tx.schema()
        .create(&config.table, |table| {
            table.foreign_id("tag_id");
            table
                .foreign(["tag_id"])
                .references(T::META.table, [T::META.key.name()])
                .cascade_on_delete();
            table.morphs(&config.morph_name);
            table.unique(["tag_id".to_owned(), config.owner_id(), config.owner_type()]);
        })
        .await
}

/// Invalid tag input. Database and translation failures retain their framework error types.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Locales used in JSON paths must be language tags, not JSON path expressions.
    #[error("invalid locale `{0}`; use letters, digits, hyphens or underscores")]
    InvalidLocale(String),
    /// Names must be a nonempty object mapping locales to nonblank strings.
    #[error("tag names must map at least one locale to a nonblank string")]
    InvalidNames,
    /// Assignment IDs must refer to saved tags.
    #[error("one or more tags do not exist")]
    UnknownTag,
    /// A scoped sync cannot attach a tag of a different type.
    #[error("one or more tags have a different type from the sync scope")]
    TypeMismatch,
    /// IDs must be distinct and generated positions must fit in an `i32`.
    #[error("tag order contains duplicate IDs or exceeds the maximum position")]
    InvalidOrder,
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
