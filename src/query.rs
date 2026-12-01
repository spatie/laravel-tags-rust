use crate::{Config, HasTags, TagModel, Tags};
use laravel::db::{self, Builder, col};
use laravel::model::Model;
use std::collections::BTreeSet;

/// Composable SQL filters on native model queries, scoped to their morph aliases.
pub trait TagQuery: Sized {
    /// Tag model selected by the owner.
    type Tag: TagModel;
    /// Match at least one ID. Empty input matches nothing.
    #[must_use]
    fn with_any_tags(self, ids: &[i64]) -> Self;
    /// Match every ID. Empty input leaves the query unchanged.
    #[must_use]
    fn with_all_tags(self, ids: &[i64]) -> Self;
    /// Exclude models with any of these IDs.
    #[must_use]
    fn without_tags(self, ids: &[i64]) -> Self;
    /// Match at least one tag in any of these namespaces.
    #[must_use]
    fn with_any_tag_types(self, types: &[&str]) -> Self;
    /// Match any localized name/slug in the exact namespace, without creating tags.
    #[must_use]
    fn with_any_tag_names(
        self,
        tags: &Tags<Self::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self;
    /// Require every name/slug in the namespace. Missing names match nothing.
    #[must_use]
    fn with_all_tag_names(
        self,
        tags: &Tags<Self::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self;
    /// Exclude localized names/slugs in the namespace.
    #[must_use]
    fn without_tag_names(
        self,
        tags: &Tags<Self::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self;
    /// Match any localized name/slug across all namespaces.
    #[must_use]
    fn with_any_tag_names_of_any_type(self, tags: &Tags<Self::Tag>, names: &[&str]) -> Self;
    /// Require every matching tag across all namespaces. Unknown names match nothing.
    #[must_use]
    fn with_all_tag_names_of_any_type(self, tags: &Tags<Self::Tag>, names: &[&str]) -> Self;
}

impl<M: HasTags> TagQuery for Builder<M> {
    type Tag = M::Tag;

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
        let tag_ids = db::table(M::Tag::META.table)
            .select([M::Tag::META.key.name()])
            .filter(col(M::Tag::TYPE.name()).is_in(types));
        self.filter(model_key::<M>().is_in(assignments::<M>().filter(col("tag_id").is_in(tag_ids))))
    }

    fn with_any_tag_names(
        self,
        tags: &Tags<M::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self {
        let tag_ids = tags
            .matching_many(names, tag_type)
            .select_column(M::Tag::META.key.name());
        self.filter(model_key::<M>().is_in(assignments::<M>().filter(col("tag_id").is_in(tag_ids))))
    }

    fn with_all_tag_names(
        mut self,
        tags: &Tags<M::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self {
        for name in names {
            self = self.with_any_tag_names(tags, &[*name], tag_type);
        }
        self
    }

    fn without_tag_names(
        self,
        tags: &Tags<M::Tag>,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> Self {
        let tag_ids = tags
            .matching_many(names, tag_type)
            .select_column(M::Tag::META.key.name());
        self.filter(
            model_key::<M>().is_not_in(assignments::<M>().filter(col("tag_id").is_in(tag_ids))),
        )
    }

    fn with_any_tag_names_of_any_type(self, tags: &Tags<M::Tag>, names: &[&str]) -> Self {
        let tag_ids = Tags::<M::Tag>::ordered()
            .filter(db::any(names.iter().map(|name| tags.name_condition(name))))
            .select_column(M::Tag::META.key.name());
        self.filter(model_key::<M>().is_in(assignments::<M>().filter(col("tag_id").is_in(tag_ids))))
    }

    fn with_all_tag_names_of_any_type(mut self, tags: &Tags<M::Tag>, names: &[&str]) -> Self {
        let config = Config::current();
        for name in names {
            let matching = tags
                .matching_any_type(name)
                .select_column(M::Tag::META.key.name());
            // A matching name can identify several tags in distinct namespaces. Require each one.
            let missing = db::table(M::Tag::META.table)
                .filter(col(M::Tag::META.key.name()).is_in(matching))
                .filter(
                    col(M::Tag::META.key.name()).is_not_in(
                        db::table(config.table.as_str())
                            .select(["tag_id"])
                            .filter(col(config.owner_type()).eq(M::META.morph))
                            .filter(col(config.owner_id()).eq(model_key::<M>())),
                    ),
                );
            self = self
                .with_any_tag_names_of_any_type(tags, &[*name])
                .filter(!db::exists(missing));
        }
        self
    }
}

fn model_key<M: HasTags>() -> db::Expr {
    col(format!("{}.{}", M::META.table, M::META.key.name()))
}

fn assignments<M: HasTags>() -> Builder {
    let config = Config::current();
    db::table(config.table.as_str())
        .select([config.owner_id()])
        .filter(col(config.owner_type()).eq(M::META.morph))
}
