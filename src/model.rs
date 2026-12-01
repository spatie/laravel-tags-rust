use laravel::db::{self, Json};
use laravel::model::{Changes, Column, CreateBuilder, Draft, Model};
use serde_json::{Value, json};
use spatie_translatable::HasTranslations;

use crate::{Config, Error};

/// A native tag model, selected at compile time instead of a configured class name.
///
/// Implement this on a `#[model(hooks)]` with JSON name/slug fields, an optional string type
/// and optional integer order. Extra fields, custom keys, native relations and model hooks
/// remain application-owned. Call [`creating`] and [`updating`] from its native hooks.
pub trait TagModel: Model<Key = i64> + HasTranslations {
    /// Start the model's native query, retaining its table and connection metadata.
    fn query() -> laravel::db::Builder<Self>;

    /// Localized names.
    const NAME: Column<Self, Json<Value>>;
    /// Localized slugs.
    const SLUG: Column<Self, Json<Value>>;
    /// Optional namespace.
    const TYPE: Column<Self, Option<String>>;
    /// Display order.
    const ORDER: Column<Self, Option<i32>>;

    /// Create a tag using native hooks. Override to supply additional required fields.
    ///
    /// # Errors
    /// Returns validation, model hook or database errors when creation fails.
    fn create_tag(
        names: Value,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<Self>> + Send {
        CreateBuilder::<Self>::new()
            .set(Self::NAME, Json(names))
            .set(Self::SLUG, Json(json!({})))
            .set(Self::TYPE, tag_type.map(str::to_owned))
            .set(Self::ORDER, None::<i32>)
            .into_future()
    }
}

/// Initialize localized slugs and append order in a custom tag model's `creating` hook.
///
/// # Errors
/// Returns [`Error::InvalidNames`] or [`Error::InvalidLocale`] for invalid names,
/// [`Error::InvalidOrder`] if the next position overflows, or a database error.
pub async fn creating<T: TagModel>(draft: &mut Draft<T>) -> laravel::Result<()> {
    let names = draft.get(T::NAME).ok_or(Error::InvalidNames)?;
    draft.set(T::SLUG, Json(slugs(&names.0)?));
    if draft.get(T::ORDER).is_none_or(Option::is_none) {
        let maximum = table::<T>(T::META.table)
            .max::<i32>(T::ORDER.name())
            .await?
            .unwrap_or(0);
        draft.set(
            T::ORDER,
            Some(maximum.checked_add(1).ok_or(Error::InvalidOrder)?),
        );
    }
    Ok(())
}

/// Regenerate localized slugs when names change in a custom tag model's `updating` hook.
///
/// # Errors
/// Returns [`Error::InvalidNames`] or [`Error::InvalidLocale`] for invalid names,
/// or a translation error if the model does not expose its slug column.
#[expect(
    clippy::unused_async,
    reason = "Matches the native model hook for direct delegation"
)]
pub async fn updating<T: TagModel>(tag: &mut T, changes: &Changes<T>) -> laravel::Result<()> {
    if changes.has(T::NAME) {
        let slugs = slugs(&T::NAME.get(tag).0)?;
        *tag.translation_attribute_mut(T::SLUG.name())? = slugs;
    }
    Ok(())
}

pub(crate) fn table<T: TagModel>(name: &str) -> db::Builder {
    let query = db::table(name);
    match T::META.connection {
        Some(connection) => query.connection(connection),
        None => query,
    }
}

pub(crate) fn connection<T: TagModel>() -> laravel::Result<db::AnyConnection> {
    match T::META.connection {
        Some(connection) => db::connection(connection),
        None => db::default_connection(),
    }
}

pub(crate) fn validate_locale(locale: &str) -> laravel::Result<()> {
    if locale.is_empty()
        || !locale
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(Error::InvalidLocale(locale.into()).into());
    }
    Ok(())
}

fn slugs(names: &Value) -> laravel::Result<Value> {
    let names = names
        .as_object()
        .filter(|names| !names.is_empty())
        .ok_or(Error::InvalidNames)?;
    let config = Config::current();
    let mut slugs = serde_json::Map::new();
    for (locale, name) in names {
        validate_locale(locale)?;
        let name = name
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .ok_or(Error::InvalidNames)?;
        slugs.insert(
            locale.clone(),
            Value::String((config.slugger)(name, locale)),
        );
    }
    Ok(Value::Object(slugs))
}
