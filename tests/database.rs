//! Observable behavior on the real framework, migration runner, models and database.

use laravel::Application;
use laravel::config::{Env, database::ConnectionConfig};
use laravel::db::{self, Json, col};
use laravel::model::model;
use laravel::testing::MakesConsoleRequests;
use serde_json::json;
use spatie_tags::spatie_translatable::{HasTranslations, Translatable};
use spatie_tags::{Error, HasTags, Tag, TagQuery, Taggable, Tags};

#[model(morph = "App\\Models\\Post")]
struct Post {
    pub id: i64,
    pub title: String,
    pub published: bool,
    pub archived: bool,
    pub original_content: bool,
}

impl HasTags for Post {
    type Tag = Tag;
}

fn application(url: &str) -> Application {
    let url = url.to_owned();
    Application::configure()
        .replace_env(Env::default())
        .with_config(move |config, _| {
            let mut connection = ConnectionConfig::new(&url);
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .with_migrations(laravel_rust_database_macros::migrations!(
            "tests/migrations"
        ))
        .create()
}

async fn boot() -> Application {
    let app = application("sqlite::memory:");
    app.command("migrate --force").await.assert_successful();
    app
}

async fn post(title: &str, published: bool) -> laravel::Result<Post> {
    Post::create()
        .title(title)
        .published(published)
        .archived(false)
        .original_content(true)
        .await
}

#[tokio::test]
async fn translated_names_generate_slugs_and_survive_reopen() -> laravel::Result<()> {
    let directory = tempfile::tempdir()?;
    let url = format!(
        "sqlite://{}?mode=rwc",
        directory.path().join("tags.sqlite").display()
    );
    let id = {
        let app = application(&url);
        app.command("migrate --force").await.assert_successful();
        app.scope(async || -> laravel::Result<i64> {
            let en = Tags::new("en")?;
            let mut tag = en
                .create(json!({"en":"Café & Rust", "nl":"Een café"}), None)
                .await?;
            assert_eq!(tag.slug.0, json!({"en":"cafe-rust", "nl":"een-cafe"}));
            assert!(tag.created_at.is_some());
            assert_eq!(en.find_or_create("cafe-rust", None).await?.id, tag.id);
            assert_eq!(
                Tags::new("nl")?.find("Een café", None).await?.unwrap().id,
                tag.id
            );
            assert!(Tags::new("fr")?.find("Café & Rust", None).await?.is_none());
            let typed = en.find_or_create("Café & Rust", Some("topic")).await?;
            assert_ne!(typed.id, tag.id);
            Tags::new("nl")?.rename(&mut tag, "Een nieuwe naam").await?;
            Ok(tag.id)
        })
        .await?
    };
    let app = application(&url);
    app.scope(async || -> laravel::Result<()> {
        let mut tag = Tag::find_or_fail(id).await?;
        assert_eq!(
            tag.name.0,
            json!({"en":"Café & Rust", "nl":"Een nieuwe naam"})
        );
        assert_eq!(
            tag.slug.0,
            json!({"en":"cafe-rust", "nl":"een-nieuwe-naam"})
        );
        let settings = Translatable {
            locale: "nl".into(),
            ..Default::default()
        };
        assert_eq!(
            tag.translations(&settings).get_attribute("name")?,
            json!("Een nieuwe naam")
        );
        assert_eq!(Tags::<Tag>::types().await?, ["topic"]);
        assert_eq!(Tags::new("en")?.containing("RUST").count().await?, 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn imported_json_and_polymorphic_assignments_keep_identity_and_slug() -> laravel::Result<()> {
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        // Synthetic rows in the existing schema, not an export from production.
        db::table("tags")
            .insert(db::values! {
                "id": 73_i64,
                "name": Json(json!({"en":"Old display name", "nl":"Oude naam"})),
                "slug": Json(json!({"en":"historic-url", "nl":"oude-url"})),
                "type": Option::<String>::None,
                "order_column": Option::<i32>::None,
            })
            .await?;
        let post = post("Imported post", true).await?;
        db::table("taggables")
            .insert(db::values! {
                "tag_id": 73_i64, "taggable_id": post.id, "taggable_type": "App\\Models\\Post",
            })
            .await?;
        let en = Tags::new("en")?;
        let tag = en.find_or_create("historic-url", None).await?;
        assert_eq!(tag.id, 73);
        assert_eq!(tag.slug.0["en"], "historic-url");
        assert_eq!(post.taggable().tags().first().await?.unwrap().id, 73);
        assert_eq!(Post::query().with_any_tags(&[73]).count().await?, 1);
        Taggable::new("App\\Models\\Video", post.id)
            .sync(&[73])
            .await?;
        post.taggable().sync(&[]).await?;
        assert!(
            Taggable::new("App\\Models\\Video", post.id)
                .has_tag(73)
                .await?
        );
        assert!(!post.taggable().has_tag(73).await?);
        assert_eq!(Tag::find_or_fail(73).await?.slug.0["en"], "historic-url");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn scoped_sync_is_atomic_and_never_changes_other_types_or_models() -> laravel::Result<()> {
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        let tags = Tags::new("en")?;
        let a = tags.find_or_create("alpha", None).await?;
        let b = tags.find_or_create("beta", Some("topic")).await?;
        let c = tags.find_or_create("gamma", Some("topic")).await?;
        let first = post("first", true).await?;
        let second = post("second", true).await?;
        first.taggable().attach(&[a.id, b.id, a.id]).await?;
        second.taggable().attach(&[b.id]).await?;
        let video = Taggable::new("video", first.id);
        video.attach(&[b.id]).await?;
        first
            .taggable()
            .sync_with_type(&[c.id], Some("topic"))
            .await?;
        assert_eq!(
            first
                .taggable()
                .tags()
                .get()
                .await?
                .iter()
                .map(|tag| tag.id)
                .collect::<Vec<_>>(),
            [a.id, c.id]
        );
        assert!(second.taggable().has_tag(b.id).await?);
        assert!(video.has_tag(b.id).await?);
        let error = first
            .taggable()
            .sync_with_type(&[a.id], Some("topic"))
            .await
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<Error>(),
            Some(Error::TypeMismatch)
        ));
        let error = first.taggable().sync(&[b.id, 9999]).await.unwrap_err();
        assert!(matches!(
            error.downcast_ref::<Error>(),
            Some(Error::UnknownTag)
        ));
        assert!(first.taggable().has_tag(c.id).await?);
        assert!(!first.taggable().has_tag(b.id).await?);
        first.taggable().sync_with_type(&[], None).await?;
        assert!(!first.taggable().has_tag(a.id).await?);
        assert!(first.taggable().has_tag(c.id).await?);
        assert_eq!(first.taggable().detach(&[c.id]).await?, 1);
        assert_eq!(first.taggable().detach(&[c.id]).await?, 0);
        assert_eq!(Tag::query().count().await?, 3);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn name_sync_deduplicates_clears_and_rolls_back_failed_creation() -> laravel::Result<()> {
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        let tags = Tags::new("en")?;
        let post = post("A post", true).await?;
        let resolved = post
            .taggable()
            .sync_names(&tags, &["Rust tips", "rust-tips", "Rust tips"], None)
            .await?;
        assert_eq!(resolved.len(), 1);
        assert_eq!(post.taggable().tags().count().await?, 1);
        assert!(
            post.taggable()
                .sync_names(&tags, &["A new tag", "  "], None)
                .await
                .is_err()
        );
        assert_eq!(Tag::query().count().await?, 1);
        assert!(post.taggable().has_tag(resolved[0].id).await?);
        post.taggable().sync_names(&tags, &[], None).await?;
        assert_eq!(post.taggable().tags().count().await?, 0);
        assert_eq!(Tag::query().count().await?, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn any_all_and_without_filters_compose_with_publication_and_pagination() -> laravel::Result<()>
{
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        let tags = Tags::new("en")?;
        let a = tags.find_or_create("Rust tips", None).await?;
        let b = tags.find_or_create("php", None).await?;
        let typed = tags.find_or_create("php", Some("topic")).await?;
        let first = post("first", true).await?;
        let second = post("second", true).await?;
        let draft = post("draft", false).await?;
        let empty = post("empty", true).await?;
        first.taggable().sync(&[a.id, b.id]).await?;
        second.taggable().sync(&[b.id, typed.id]).await?;
        draft.taggable().sync(&[a.id]).await?;
        Taggable::new("video", empty.id).sync(&[a.id, b.id]).await?;
        let query = Post::query()
            .filter(Post::published.eq(true))
            .with_any_tag_names(&tags, &["rust-tips", "missing"], None);
        assert_eq!(query.count().await?, 1);
        assert_eq!(query.order_by("id").limit(1).get().await?[0].id, first.id);
        assert_eq!(
            Post::query()
                .with_all_tags(&[a.id, b.id, b.id])
                .get()
                .await?[0]
                .id,
            first.id
        );
        assert_eq!(
            Post::query()
                .with_all_tag_names(&tags, &["php", "missing"], None)
                .count()
                .await?,
            0
        );
        assert_eq!(
            Post::query()
                .without_tag_names(&tags, &["php"], None)
                .order_by("id")
                .get()
                .await?
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>(),
            [draft.id, empty.id]
        );
        assert_eq!(Post::query().without_tags(&[a.id]).count().await?, 2);
        assert_eq!(
            Post::query().with_any_tag_types(&["topic"]).get().await?[0].id,
            second.id
        );
        assert_eq!(Post::query().with_any_tags(&[]).count().await?, 0);
        assert_eq!(Post::query().with_all_tags(&[]).count().await?, 4);
        assert_eq!(Post::query().without_tags(&[]).count().await?, 4);
        assert_eq!(
            Post::query()
                .with_any_tag_names(&tags, &[], None)
                .count()
                .await?,
            0
        );
        assert_eq!(
            Post::query()
                .with_all_tag_names(&tags, &[], None)
                .count()
                .await?,
            4
        );
        assert_eq!(
            Post::query()
                .without_tag_names(&tags, &[], None)
                .count()
                .await?,
            4
        );
        assert_eq!(Tag::query().count().await?, 3);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn model_updates_generate_slugs_and_order_controls_reads() -> laravel::Result<()> {
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        let tags = Tags::new("en")?;
        let mut a = tags.find_or_create("alpha", None).await?;
        let b = tags.find_or_create("beta", None).await?;
        let c = tags.find_or_create("gamma", None).await?;
        assert_eq!(
            (a.order_column, b.order_column, c.order_column),
            (Some(1), Some(2), Some(3))
        );
        a.update()
            .name(Json(json!({"en":"New name", "de":"Grüße"})))
            .await?;
        assert_eq!(
            Tag::find_or_fail(a.id).await?.slug.0,
            json!({"en":"new-name", "de":"grusse"})
        );
        Tags::<Tag>::set_order(&[c.id, a.id, b.id]).await?;
        let post = post("A post", true).await?;
        post.taggable().attach(&[a.id, b.id, c.id]).await?;
        assert_eq!(
            post.taggable()
                .tags()
                .get()
                .await?
                .iter()
                .map(|tag| tag.id)
                .collect::<Vec<_>>(),
            [c.id, a.id, b.id]
        );
        let error = Tags::<Tag>::set_order(&[a.id, 9999]).await.unwrap_err();
        assert!(matches!(
            error.downcast_ref::<Error>(),
            Some(Error::UnknownTag)
        ));
        let error = Tags::<Tag>::set_order(&[a.id, a.id]).await.unwrap_err();
        assert!(matches!(
            error.downcast_ref::<Error>(),
            Some(Error::InvalidOrder)
        ));
        assert_eq!(Tag::find_or_fail(c.id).await?.order_column, Some(1));
        let deleted_id = b.id;
        b.delete().await?;
        assert!(!post.taggable().has_tag(deleted_id).await?);
        assert_eq!(post.taggable().detach_all().await?, 2);
        let manual = Tag::create()
            .name(Json(json!({"en":"Manual order"})))
            .slug(Json(json!({})))
            .r#type(None::<String>)
            .order_column(Some(20))
            .await?;
        assert_eq!(manual.order_column, Some(20));
        assert_eq!(
            tags.find_or_create("Last", None).await?.order_column,
            Some(21)
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn invalid_names_and_json_path_locales_are_rejected_without_writes() -> laravel::Result<()> {
    let error = Tags::new("en->secret").unwrap_err();
    assert!(
        matches!(error.downcast_ref::<Error>(), Some(Error::InvalidLocale(locale)) if locale == "en->secret")
    );
    let app = boot().await;
    app.scope(async || -> laravel::Result<()> {
        let tags = Tags::new("pt-BR")?;
        for names in [
            json!({}),
            json!({"en": false}),
            json!({"en":""}),
            json!({"en->bad":"text"}),
            json!([]),
        ] {
            assert!(tags.create(names, None).await.is_err());
        }
        let tag = tags.find_or_create("Olá mundo", None).await?;
        assert_eq!(tag.slug.0["pt-BR"], "ola-mundo");
        assert_eq!(Tag::query().count().await?, 1);
        assert_eq!(
            tags.find("' OR 1=1 --", None).await?.map(|tag| tag.id),
            None
        );
        assert_eq!(
            db::table("tags")
                .filter(col("name->pt-BR").eq("Olá mundo"))
                .count()
                .await?,
            1
        );
        Ok(())
    })
    .await
}
