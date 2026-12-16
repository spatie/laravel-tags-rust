use std::collections::BTreeSet;
use std::marker::PhantomData;

use laravel::db::{self, Builder, col};
use laravel::model::Model;

use crate::model::{connection, table};
use crate::{Config, Error, Tag, TagModel, Tags};

/// A saved model's polymorphic identity. The alias must match the stored value exactly.
#[must_use]
#[derive(Debug, Clone, Copy)]
pub struct Taggable<'a, T: TagModel = Tag> {
    morph_type: &'a str,
    id: i64,
    model: PhantomData<fn() -> T>,
}

impl<'a> Taggable<'a> {
    /// Use an existing morph alias and saved numeric key.
    pub fn new(morph_type: &'a str, id: i64) -> Self {
        Self::for_model(morph_type, id)
    }
}

impl<'a, T: TagModel> Taggable<'a, T> {
    /// Select an application's custom native tag model.
    pub fn for_model(morph_type: &'a str, id: i64) -> Self {
        Self {
            morph_type,
            id,
            model: PhantomData,
        }
    }

    /// Query attached tags in global order, with ordinary filters and pagination.
    pub fn tags(&self) -> Builder<T> {
        Tags::<T>::ordered().filter(col(T::META.key.name()).is_in(self.pivot().select(["tag_id"])))
    }

    /// Query attached tags only in the exact namespace, including the untyped namespace.
    pub fn tags_with_type(&self, tag_type: Option<&str>) -> Builder<T> {
        self.tags().filter(col(T::TYPE.name()).eq(tag_type))
    }

    /// Load ordered tags with localized name/slug values, without changing the stored JSON.
    /// Missing locales produce `None`; this view does not apply translation fallback.
    ///
    /// # Errors
    /// Returns a database error if the tags cannot be loaded.
    pub async fn translated(&self, tags: &Tags<T>) -> laravel::Result<Vec<TranslatedTag<T>>> {
        Ok(self
            .tags()
            .get()
            .await?
            .into_iter()
            .map(|tag| {
                let name_translated = T::NAME
                    .get(&tag)
                    .0
                    .get(tags.locale())
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let slug_translated = T::SLUG
                    .get(&tag)
                    .0
                    .get(tags.locale())
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                TranslatedTag {
                    tag,
                    name_translated,
                    slug_translated,
                }
            })
            .collect())
    }

    /// Attach existing IDs without detaching others. Duplicates are harmless.
    ///
    /// # Errors
    /// Returns [`Error::UnknownTag`] for missing IDs or a database error. Writes roll back.
    pub async fn attach(&self, ids: &[i64]) -> laravel::Result<()> {
        connection::<T>()?
            .transaction(async |_| {
                self.validate(ids, Scope::All).await?;
                self.insert(ids).await
            })
            .await
    }

    /// Replace all assignments, including typed ones. Empty input clears the list.
    ///
    /// # Errors
    /// Returns [`Error::UnknownTag`] for missing IDs or a database error. Writes roll back.
    pub async fn sync(&self, ids: &[i64]) -> laravel::Result<()> {
        self.sync_scope(ids, Scope::All).await
    }

    /// Replace assignments in one exact namespace, preserving the other namespaces.
    ///
    /// # Errors
    /// Returns [`Error::UnknownTag`] for missing IDs, [`Error::TypeMismatch`] for IDs
    /// outside the namespace, or a database error. Writes roll back.
    pub async fn sync_with_type(&self, ids: &[i64], tag_type: Option<&str>) -> laravel::Result<()> {
        self.sync_scope(ids, Scope::Type(tag_type)).await
    }

    /// Resolve names/slugs in one namespace and replace the entire list atomically.
    ///
    /// # Errors
    /// Returns validation, model hook or database errors. New tags and assignments roll back.
    pub async fn sync_names(
        &self,
        tags: &Tags<T>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<Vec<T>> {
        self.write_names(tags, names, tag_type, NameWrite::Sync)
            .await
    }

    /// Resolve names/slugs and attach them without replacing existing assignments.
    ///
    /// # Errors
    /// Returns validation, model hook or database errors. New tags and assignments roll back.
    pub async fn attach_names(
        &self,
        tags: &Tags<T>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<Vec<T>> {
        self.write_names(tags, names, tag_type, NameWrite::Attach)
            .await
    }

    /// Resolve names/slugs and replace only assignments in this exact namespace.
    ///
    /// # Errors
    /// Returns validation, model hook or database errors. New tags and assignments roll back.
    pub async fn sync_names_with_type(
        &self,
        tags: &Tags<T>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<Vec<T>> {
        self.write_names(tags, names, tag_type, NameWrite::Scoped)
            .await
    }

    async fn write_names(
        &self,
        tags: &Tags<T>,
        names: &[&str],
        tag_type: Option<&str>,
        mode: NameWrite,
    ) -> laravel::Result<Vec<T>> {
        let connection = connection::<T>()?;
        // Laravel 0.4's larger transaction state would otherwise be stored inline in the caller's future.
        Box::pin(connection.transaction(async |_| {
            // Keep nested transaction state off the caller's stack to avoid HTTP handler overflows.
            let mut resolved = Box::pin(tags.find_many_or_create(names, tag_type)).await?;
            let mut seen = BTreeSet::new();
            resolved.retain(|tag| seen.insert(*T::META.key.get(tag)));
            let ids: Vec<_> = resolved.iter().map(|tag| *T::META.key.get(tag)).collect();
            // Bound the caller's future size despite nested transaction state.
            match mode {
                NameWrite::Attach => Box::pin(self.attach(&ids)).await?,
                NameWrite::Sync => Box::pin(self.sync(&ids)).await?,
                NameWrite::Scoped => Box::pin(self.sync_with_type(&ids, tag_type)).await?,
            }
            Ok(resolved)
        }))
        .await
    }

    /// Detach matching names/slugs without creating unknown names or deleting tag rows.
    ///
    /// # Errors
    /// Returns a database error if assignments cannot be deleted.
    pub async fn detach_names(
        &self,
        tags: &Tags<T>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<u64> {
        let ids = tags
            .matching_many(names, tag_type)
            .select_column(T::META.key.name());
        self.pivot().filter(col("tag_id").is_in(ids)).delete().await
    }

    /// Remove only these assignments; never deletes the tag rows.
    ///
    /// # Errors
    /// Returns a database error if assignments cannot be deleted.
    pub async fn detach(&self, ids: &[i64]) -> laravel::Result<u64> {
        self.pivot().filter(col("tag_id").is_in(ids)).delete().await
    }

    /// Remove all assignments for this identity.
    ///
    /// # Errors
    /// Returns a database error if assignments cannot be deleted.
    pub async fn detach_all(&self) -> laravel::Result<u64> {
        self.pivot().delete().await
    }

    /// Test an existing assignment without loading all tags.
    ///
    /// # Errors
    /// Returns a database error if the assignment cannot be queried.
    pub async fn has_tag(&self, id: i64) -> laravel::Result<bool> {
        self.pivot().filter(col("tag_id").eq(id)).exists().await
    }

    /// Test an attached localized name or slug in one exact namespace.
    ///
    /// # Errors
    /// Returns a database error if the assignment cannot be queried.
    pub async fn has_name(
        &self,
        tags: &Tags<T>,
        name: &str,
        tag_type: Option<&str>,
    ) -> laravel::Result<bool> {
        self.tags_with_type(tag_type)
            .filter(tags.name_condition(name))
            .exists()
            .await
    }

    fn pivot(&self) -> Builder {
        let config = Config::current();
        table::<T>(&config.table)
            .filter(col(config.owner_type()).eq(self.morph_type))
            .filter(col(config.owner_id()).eq(self.id))
    }

    async fn validate(&self, ids: &[i64], scope: Scope<'_>) -> laravel::Result<()> {
        let count = ids.iter().collect::<BTreeSet<_>>().len() as u64;
        let query = table::<T>(T::META.table).filter(col(T::META.key.name()).is_in(ids));
        if query.count().await? != count {
            return Err(Error::UnknownTag.into());
        }
        if let Scope::Type(tag_type) = scope
            && query
                .filter(col(T::TYPE.name()).eq(tag_type))
                .count()
                .await?
                != count
        {
            return Err(Error::TypeMismatch.into());
        }
        Ok(())
    }

    async fn insert(&self, ids: &[i64]) -> laravel::Result<()> {
        let config = Config::current();
        for id in ids.iter().copied().collect::<BTreeSet<_>>() {
            let values = db::values! { "tag_id": id }
                .set(config.owner_type(), self.morph_type)
                .set(config.owner_id(), self.id);
            table::<T>(&config.table).insert_or_ignore(values).await?;
        }
        Ok(())
    }

    async fn sync_scope(&self, ids: &[i64], scope: Scope<'_>) -> laravel::Result<()> {
        connection::<T>()?
            .transaction(async |_| {
                self.validate(ids, scope).await?;
                let mut obsolete = self.pivot().filter(col("tag_id").is_not_in(ids));
                if let Scope::Type(tag_type) = scope {
                    obsolete = obsolete.filter(
                        col("tag_id").is_in(
                            table::<T>(T::META.table)
                                .select([T::META.key.name()])
                                .filter(col(T::TYPE.name()).eq(tag_type)),
                        ),
                    );
                }
                obsolete.delete().await?;
                self.insert(ids).await
            })
            .await
    }
}

#[derive(Clone, Copy)]
enum Scope<'a> {
    All,
    Type(Option<&'a str>),
}

enum NameWrite {
    Attach,
    Sync,
    Scoped,
}

/// An ordered tag with localized values beside its original JSON columns.
#[derive(Clone, Debug, serde::Serialize)]
pub struct TranslatedTag<T> {
    /// The complete native model.
    #[serde(flatten)]
    pub tag: T,
    /// Name in the requested locale, if present.
    pub name_translated: Option<String>,
    /// Slug in the requested locale, if present.
    pub slug_translated: Option<String>,
}

/// Opt a native numeric-key model into tag assignment and query extensions.
///
/// Set its morph alias with `#[model(morph = "...")]`. The owner and tag model must use
/// the same connection. Assignment operations follow the tag model's connection metadata.
pub trait HasTags: Model<Key = i64> {
    /// The native tag model used by every assignment and query operation.
    type Tag: TagModel;

    /// This saved model's assignment API.
    fn taggable(&self) -> Taggable<'_, Self::Tag> {
        Taggable::for_model(Self::META.morph, *Self::META.key.get(self))
    }
}

/// Register native model-deleted cleanup in an application's `with_events` callback.
///
/// Bulk deletes and writes with events suppressed bypass this listener.
pub fn listen<M: HasTags>(events: &mut laravel::event::Dispatcher) {
    events.listen(
        |event: laravel::event::Event<laravel::model::Deleted<M>>| async move {
            event.model.taggable().detach_all().await?;
            Ok(())
        },
    );
}
