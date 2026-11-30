use std::collections::BTreeSet;

use laravel::db::{self, Builder, col};
use laravel::model::Model;

use crate::{Error, Tag, Tags};

/// A saved model's identity in `taggables`. The type must match the stored morph alias exactly.
#[derive(Debug, Clone, Copy)]
pub struct Taggable<'a> {
    morph_type: &'a str,
    id: i64,
}

impl<'a> Taggable<'a> {
    /// Use an existing morph alias (for example `App\Models\Post`) and saved numeric key.
    pub fn new(morph_type: &'a str, id: i64) -> Self {
        Self { morph_type, id }
    }

    /// Query attached tags in global order. Compose further filters before executing.
    pub fn tags(&self) -> Builder<Tag> {
        Tags::ordered().filter(col("tags.id").is_in(self.pivot().select(["tag_id"])))
    }

    /// Attach existing IDs without detaching others. Duplicates are harmless.
    pub async fn attach(&self, ids: &[i64]) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.validate(ids, None).await?;
            self.insert(ids).await
        })
        .await
    }

    /// Replace all assignments, including typed ones. Empty input clears the list.
    pub async fn sync(&self, ids: &[i64]) -> laravel::Result<()> {
        self.sync_scope(ids, None).await
    }

    /// Replace assignments only in the exact namespace, preserving every other namespace.
    /// `None` means the untyped namespace. Mismatched IDs reject the whole change.
    pub async fn sync_with_type(&self, ids: &[i64], tag_type: Option<&str>) -> laravel::Result<()> {
        self.sync_scope(ids, Some(tag_type)).await
    }

    /// Resolve names/slugs in one namespace and replace the entire list atomically.
    /// Name resolution is locale-explicit. Repeated inputs reuse the same tag.
    pub async fn sync_names(
        &self,
        tags: &Tags,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<Vec<Tag>> {
        db::transaction(async |_| {
            let mut resolved = Vec::new();
            for name in names {
                // Nested transaction futures can overflow small caller stacks on Windows.
                let tag = Box::pin(tags.find_or_create(name, tag_type)).await?;
                if !resolved.iter().any(|existing: &Tag| existing.id == tag.id) {
                    resolved.push(tag);
                }
            }
            let ids: Vec<_> = resolved.iter().map(|tag| tag.id).collect();
            Box::pin(self.sync(&ids)).await?;
            Ok(resolved)
        })
        .await
    }

    /// Remove only these assignments; never deletes the tag rows.
    pub async fn detach(&self, ids: &[i64]) -> laravel::Result<u64> {
        self.pivot().filter(col("tag_id").is_in(ids)).delete().await
    }

    /// Remove all assignments for this identity, including before deleting a model.
    pub async fn detach_all(&self) -> laravel::Result<u64> {
        self.pivot().delete().await
    }

    /// Test an existing assignment without loading all tags.
    pub async fn has_tag(&self, id: i64) -> laravel::Result<bool> {
        self.pivot().filter(col("tag_id").eq(id)).exists().await
    }

    fn pivot(&self) -> Builder {
        db::table("taggables")
            .filter(col("taggable_type").eq(self.morph_type))
            .filter(col("taggable_id").eq(self.id))
    }

    async fn validate(&self, ids: &[i64], scope: Option<Option<&str>>) -> laravel::Result<()> {
        let count = ids.iter().collect::<BTreeSet<_>>().len() as u64;
        let query = db::table("tags").filter(col("id").is_in(ids));
        if query.count().await? != count {
            return Err(Error::UnknownTag.into());
        }
        if let Some(tag_type) = scope
            && query.filter(col("type").eq(tag_type)).count().await? != count
        {
            return Err(Error::TypeMismatch.into());
        }
        Ok(())
    }

    async fn insert(&self, ids: &[i64]) -> laravel::Result<()> {
        for id in ids.iter().copied().collect::<BTreeSet<_>>() {
            db::table("taggables")
                .insert_or_ignore(db::values! {
                    "tag_id": id,
                    "taggable_type": self.morph_type,
                    "taggable_id": self.id,
                })
                .await?;
        }
        Ok(())
    }

    async fn sync_scope(&self, ids: &[i64], scope: Option<Option<&str>>) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.validate(ids, scope).await?;
            let mut obsolete = self.pivot().filter(col("tag_id").is_not_in(ids));
            if let Some(tag_type) = scope {
                obsolete = obsolete.filter(
                    col("tag_id").is_in(
                        db::table("tags")
                            .select(["id"])
                            .filter(col("type").eq(tag_type)),
                    ),
                );
            }
            obsolete.delete().await?;
            self.insert(ids).await
        })
        .await
    }
}

/// Opt a framework model with numeric keys into tag identity and query extensions.
///
/// Set `#[model(morph = "App\\Models\\Post")]` to keep an existing database's identity.
/// Tag operations use the default database connection; the model must use that connection too.
pub trait HasTags: Model<Key = i64> {
    /// This model's assignment API. Call only after saving the model.
    fn taggable(&self) -> Taggable<'_> {
        Taggable::new(Self::META.morph, *Self::META.key.get(self))
    }
}

/// Composable SQL filters on real model queries, scoped to the model's morph alias.
pub trait TagQuery: Sized {
    /// Match at least one ID. Empty input matches no models.
    fn with_any_tags(self, ids: &[i64]) -> Self;
    /// Match every ID. Empty input leaves the query unchanged.
    fn with_all_tags(self, ids: &[i64]) -> Self;
    /// Exclude models with any of these IDs. Empty input leaves the query unchanged.
    fn without_tags(self, ids: &[i64]) -> Self;
    /// Match at least one tag in any of these namespaces.
    fn with_any_tag_types(self, types: &[&str]) -> Self;
    /// Match any localized name/slug in the exact namespace. Does not create tags.
    fn with_any_tag_names(self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self;
    /// Require every name/slug in the namespace. A missing name matches no models.
    fn with_all_tag_names(self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self;
    /// Exclude localized names/slugs in the namespace. Unknown names have no effect.
    fn without_tag_names(self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self;
}

impl<M: HasTags> TagQuery for Builder<M> {
    fn with_any_tags(self, ids: &[i64]) -> Self {
        self.filter(model_key::<M>().is_in(assignments::<M>().filter(col("tag_id").is_in(ids))))
    }

    fn with_all_tags(mut self, ids: &[i64]) -> Self {
        for id in ids.iter().collect::<BTreeSet<_>>() {
            self = self.with_any_tags(&[*id]);
        }
        self
    }

    fn without_tags(self, ids: &[i64]) -> Self {
        self.filter(model_key::<M>().is_not_in(assignments::<M>().filter(col("tag_id").is_in(ids))))
    }

    fn with_any_tag_types(self, types: &[&str]) -> Self {
        let tag_ids = db::table("tags")
            .select(["id"])
            .filter(col("type").is_in(types));
        self.filter(model_key::<M>().is_in(assignments::<M>().filter(col("tag_id").is_in(tag_ids))))
    }

    fn with_any_tag_names(self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self {
        self.filter(model_key::<M>().is_in(named_assignments::<M>(tags, names, tag_type)))
    }

    fn with_all_tag_names(mut self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self {
        for name in names {
            self = self.with_any_tag_names(tags, &[*name], tag_type);
        }
        self
    }

    fn without_tag_names(self, tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Self {
        self.filter(model_key::<M>().is_not_in(named_assignments::<M>(tags, names, tag_type)))
    }
}

fn model_key<M: HasTags>() -> db::Expr {
    col(format!("{}.{}", M::META.table, M::META.key.name()))
}

fn assignments<M: HasTags>() -> Builder {
    db::table("taggables")
        .select(["taggable_id"])
        .filter(col("taggable_type").eq(M::META.morph))
}

fn named_assignments<M: HasTags>(tags: &Tags, names: &[&str], tag_type: Option<&str>) -> Builder {
    let tag_ids = db::table("tags")
        .select(["id"])
        .filter(col("type").eq(tag_type))
        .filter(db::any(names.iter().map(|name| tags.name_condition(name))));
    assignments::<M>().filter(col("tag_id").is_in(tag_ids))
}
