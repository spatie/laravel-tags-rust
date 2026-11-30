use laravel::db::{self, Builder, Json, col};
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::time::Timestamp;
use serde_json::{Value, json};
use spatie_translatable::HasTranslations;

use crate::model::{connection, table, validate_locale};
use crate::{Error, TagModel};

/// A saved tag. Names and slugs are JSON locale maps in the `tags` table.
///
/// Use single-model creates and updates to generate slugs. Bulk writes bypass hooks.
#[model(hooks)]
pub struct Tag {
    /// Database key, preserved when reading an existing database.
    pub id: i64,
    /// Localized names, such as `{"en":"Rust","nl":"Rust"}`.
    pub name: Json<Value>,
    /// Localized URL slugs.
    pub slug: Json<Value>,
    /// Optional namespace. `None` is a distinct, untyped namespace.
    pub r#type: Option<String>,
    /// Global display order; existing null values remain readable.
    pub order_column: Option<i32>,
    /// Creation time; nullable for imported rows.
    pub created_at: Option<Timestamp>,
    /// Last update time; nullable for imported rows.
    pub updated_at: Option<Timestamp>,
}

impl Hooks for Tag {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        crate::model::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        crate::model::updating(self, changes).await
    }
}

impl TagModel for Tag {
    fn query() -> Builder<Self> {
        Self::query()
    }

    const NAME: laravel::model::Column<Self, Json<Value>> = Self::name;
    const SLUG: laravel::model::Column<Self, Json<Value>> = Self::slug;
    const TYPE: laravel::model::Column<Self, Option<String>> = Self::r#type;
    const ORDER: laravel::model::Column<Self, Option<i32>> = Self::order_column;
}

impl HasTranslations for Tag {
    const TRANSLATABLE: &'static [&'static str] = &["name", "slug"];

    fn translation_attribute(&self, column: &str) -> Option<&Value> {
        match column {
            "name" => Some(&self.name.0),
            "slug" => Some(&self.slug.0),
            _ => None,
        }
    }

    fn translation_attribute_mut(
        &mut self,
        column: &str,
    ) -> spatie_translatable::Result<&mut Value> {
        match column {
            "name" => Ok(&mut self.name.0),
            "slug" => Ok(&mut self.slug.0),
            _ => Err(spatie_translatable::Error::UnknownColumn(column.into())),
        }
    }
}

/// Locale-explicit tag lookups and mutations on the selected model's connection.
#[derive(Clone, Debug)]
pub struct Tags<T: TagModel = Tag> {
    locale: String,
    model: std::marker::PhantomData<fn() -> T>,
}

impl Tags<Tag> {
    /// Select a locale. Accepts language tags such as `en`, `nl`, and `pt-BR`.
    pub fn new(locale: impl Into<String>) -> laravel::Result<Self> {
        let locale = locale.into();
        validate_locale(&locale)?;
        Ok(Self {
            locale,
            model: std::marker::PhantomData,
        })
    }

    /// Select a custom native tag model, including its key, fields and hooks.
    pub fn for_model<T: TagModel>(locale: impl Into<String>) -> laravel::Result<Tags<T>> {
        let locale = locale.into();
        validate_locale(&locale)?;
        Ok(Tags {
            locale,
            model: std::marker::PhantomData,
        })
    }
}

impl<T: TagModel> Tags<T> {
    /// The locale used for name and slug matching, with no implicit fallback.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Query every tag in global display order, breaking ties by ID.
    pub fn ordered() -> Builder<T> {
        T::query()
            .order_by(T::ORDER.name())
            .order_by(T::META.key.name())
    }

    /// Query an exact namespace. `None` selects only untyped tags.
    pub fn with_type(tag_type: Option<&str>) -> Builder<T> {
        Self::ordered().filter(col(T::TYPE.name()).eq(tag_type))
    }

    /// Match a name or slug in this locale and exact namespace.
    pub fn matching(&self, name: &str, tag_type: Option<&str>) -> Builder<T> {
        Self::with_type(tag_type).filter(self.name_condition(name))
    }

    /// Find a name or slug without creating rows. Duplicate imported matches use the first order/ID.
    pub async fn find(&self, name: &str, tag_type: Option<&str>) -> laravel::Result<Option<T>> {
        self.matching(name, tag_type).first().await
    }

    /// Query many names/slugs in a single lookup. Empty input matches nothing.
    pub fn matching_many(&self, names: &[&str], tag_type: Option<&str>) -> Builder<T> {
        Self::with_type(tag_type)
            .filter(db::any(names.iter().map(|name| self.name_condition(name))))
    }

    /// Resolve a batch with one initial lookup, reusing duplicates and preserving input order.
    /// A failure rolls back every newly created tag.
    pub async fn find_many_or_create(
        &self,
        names: &[&str],
        tag_type: Option<&str>,
    ) -> laravel::Result<Vec<T>> {
        connection::<T>()?
            .transaction(async |_| {
                let mut existing = self.matching_many(names, tag_type).get().await?;
                let mut resolved = Vec::with_capacity(names.len());
                for name in names {
                    let found = existing.iter().find(|tag| {
                        T::NAME.get(tag).0.get(&self.locale).and_then(Value::as_str) == Some(*name)
                            || T::SLUG.get(tag).0.get(&self.locale).and_then(Value::as_str)
                                == Some(*name)
                    });
                    let tag = if let Some(tag) = found {
                        tag.clone()
                    } else {
                        let tag = self.create(json!({&self.locale: name}), tag_type).await?;
                        existing.push(tag.clone());
                        tag
                    };
                    resolved.push(tag);
                }
                Ok(resolved)
            })
            .await
    }

    /// Resolve a name or slug, creating a translated tag if necessary.
    ///
    /// This is transactional but does not enforce uniqueness across concurrent writers:
    /// arbitrary locale maps have no natural database-wide unique key.
    pub async fn find_or_create(&self, name: &str, tag_type: Option<&str>) -> laravel::Result<T> {
        connection::<T>()?
            .transaction(async |_| {
                if let Some(tag) = self.find(name, tag_type).await? {
                    return Ok(tag);
                }
                self.create(json!({ &self.locale: name }), tag_type).await
            })
            .await
    }

    /// Create a tag with complete locale maps; slugs are generated by the model hook.
    pub async fn create(&self, names: Value, tag_type: Option<&str>) -> laravel::Result<T> {
        T::create_tag(names, tag_type).await
    }

    /// Persist a name in this locale, retaining other translations and regenerating slugs.
    pub async fn rename(&self, tag: &mut T, name: &str) -> laravel::Result<()> {
        crate::model::rename(tag, &self.locale, name).await
    }

    /// Search localized names with the database's case-insensitive LIKE operation.
    /// `%` and `_` in `search` are SQL wildcards. Values are always bound, not interpolated.
    pub fn containing(&self, search: &str) -> Builder<T> {
        Self::ordered()
            .filter(col(format!("{}->{}", T::NAME.name(), self.locale)).like(format!("%{search}%")))
    }

    /// Match names or slugs across namespaces without changing the database.
    pub fn matching_any_type(&self, name: &str) -> Builder<T> {
        Self::ordered().filter(self.name_condition(name))
    }

    /// List distinct non-null namespaces, alphabetically.
    pub async fn types() -> laravel::Result<Vec<String>> {
        table::<T>(T::META.table)
            .filter(col(T::TYPE.name()).is_not_null())
            .distinct()
            .order_by(T::TYPE.name())
            .pluck(T::TYPE.name())
            .await
    }

    /// Assign consecutive order values starting at one. Unlisted tags keep their order.
    /// Missing or duplicate IDs reject the entire operation.
    pub async fn set_order(ids: &[i64]) -> laravel::Result<()> {
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        if unique.len() != ids.len() || ids.len() > i32::MAX as usize {
            return Err(Error::InvalidOrder.into());
        }
        connection::<T>()?
            .transaction(async |_| {
                if table::<T>(T::META.table)
                    .filter(col(T::META.key.name()).is_in(ids))
                    .count()
                    .await?
                    != ids.len() as u64
                {
                    return Err(Error::UnknownTag.into());
                }
                for (index, id) in ids.iter().enumerate() {
                    table::<T>(T::META.table)
                        .filter(col(T::META.key.name()).eq(*id))
                        .update(db::Values::new().set(T::ORDER.name(), (index + 1) as i32))
                        .await?;
                }
                Ok(())
            })
            .await
    }

    pub(crate) fn name_condition(&self, name: &str) -> db::Condition {
        db::any([
            col(format!("{}->{}", T::NAME.name(), self.locale)).eq(name),
            col(format!("{}->{}", T::SLUG.name(), self.locale)).eq(name),
        ])
    }
}
