use laravel::db::{Builder, Json};
use laravel::model::{Changes, Column, Draft, Hooks, model};
use laravel::time::Timestamp;
use serde_json::Value;
use spatie_translatable::HasTranslations;

use crate::TagModel;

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

    const NAME: Column<Self, Json<Value>> = Self::name;
    const SLUG: Column<Self, Json<Value>> = Self::slug;
    const TYPE: Column<Self, Option<String>> = Self::r#type;
    const ORDER: Column<Self, Option<i32>> = Self::order_column;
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
