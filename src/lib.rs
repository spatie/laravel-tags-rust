#![doc = include_str!("../README.md")]

mod assignments;
mod tag;

pub use assignments::{HasTags, TagQuery, Taggable};
pub use spatie_translatable;
pub use tag::{Tag, Tags};

/// Create the `tags` and `taggables` tables inside a framework migration.
///
/// Run only for a fresh database. Existing tables need no conversion.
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
    tx.schema()
        .create("taggables", |table| {
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            table.morphs("taggable");
            table.unique(["tag_id", "taggable_id", "taggable_type"]);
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
    /// An order is ambiguous when the same tag occurs twice.
    #[error("tag order contains duplicate IDs or is too long")]
    InvalidOrder,
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
