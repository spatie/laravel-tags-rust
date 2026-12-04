//! Scenarios ported from `TagTest`, `HasTagsTest` and `HasTagsScopesTest`.
use std::sync::{Arc, Mutex};

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, sqlx::sqlite::SqliteConnectOptions};
use laravel::model::model;
use laravel::testing::InteractsWithDatabase;
use spatie_tags::{HasTags, Tag, TagQuery, Taggable, Tags};

#[model(morph = "post")]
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

/// Native owner factory used by the tagging scenarios.
#[laravel::model::factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(_fake: &mut laravel::model::Faker) -> impl laravel::model::IntoCreate<Post> {
        Post::create()
            .title("A tagged post")
            .published(true)
            .archived(false)
            .original_content(true)
    }
}

fn application() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            // RefreshDatabase round-trips this filename through a URL on Windows too.
            let filename = concat!(env!("CARGO_MANIFEST_DIR"), "/tags-features").replace('\\', "/");
            let mut connection = match std::env::var("TEST_DATABASE_URL") {
                Ok(url) => ConnectionConfig::new(url),
                Err(_) => ConnectionConfig::sqlite(
                    SqliteConnectOptions::new()
                        .filename(filename)
                        .in_memory(true),
                ),
            };
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .with_events(|events, _| spatie_tags::listen::<Post>(events))
        .with_migrations(laravel_rust_database_macros::migrations!(
            "tests/migrations"
        ))
        .refresh_database()
        .create()
}

async fn post(title: &str) -> laravel::Result<Post> {
    laravel::model::create!(Post::factory() { title: title }).await
}

#[test]
fn name_assignment_futures_stay_small_for_nested_http_handlers() {
    let tags = Tags::new("en").unwrap();
    let owner = Taggable::new("post", 1);
    let names = ["rust"];
    for (operation, size) in [
        (
            "sync_names",
            size_of_val(&owner.sync_names(&tags, &names, None)),
        ),
        (
            "attach_names",
            size_of_val(&owner.attach_names(&tags, &names, None)),
        ),
        (
            "sync_names_with_type",
            size_of_val(&owner.sync_names_with_type(&tags, &names, Some("topic"))),
        ),
    ] {
        // Leave layout headroom without allowing large nested transaction futures inline.
        assert!(
            size <= 4096,
            "{operation} future is {size} bytes, exceeding 4096"
        );
    }
}

#[laravel::test(app = application)]
async fn batch_resolution_reuses_slugs_duplicates_and_one_lookup() -> laravel::Result<()> {
    let tags = Tags::new("en")?;
    let existing = tags.find_or_create("Some Tag", None).await?;
    let resolved = tags
        .find_many_or_create(&["some-tag", "new", "new"], None)
        .await?;
    assert_eq!(
        resolved.iter().map(|t| t.id).collect::<Vec<_>>(),
        [existing.id, resolved[1].id, resolved[1].id]
    );
    assert_eq!(Tag::query().count().await?, 2);
    let queries = Arc::new(Mutex::new(Vec::new()));
    db::listen({
        let queries = queries.clone();
        move |query| {
            queries.lock().unwrap().push(query.sql.clone());
        }
    });
    tags.find_many_or_create(&["Some Tag", "new"], None).await?;
    assert_eq!(
        queries
            .lock()
            .unwrap()
            .iter()
            .filter(|sql| sql.to_lowercase().starts_with("select"))
            .count(),
        1
    );
    Ok(())
}

#[laravel::test(app = application)]
async fn name_assignment_and_scoped_sync_preserve_other_namespaces() -> laravel::Result<()> {
    let tags = Tags::new("en")?;
    let owner = post("first").await?;
    let other = post("second").await?;
    owner
        .taggable()
        .attach_names(&tags, &["one", "one"], None)
        .await?;
    owner
        .taggable()
        .attach_names(&tags, &["one", "two"], Some("topic"))
        .await?;
    other
        .taggable()
        .attach_names(&tags, &["one"], Some("topic"))
        .await?;
    owner
        .taggable()
        .sync_names_with_type(&tags, &["three"], Some("topic"))
        .await?;
    assert_eq!(owner.taggable().tags().count().await?, 2);
    assert!(owner.taggable().has_name(&tags, "one", None).await?);
    assert!(
        !owner
            .taggable()
            .has_name(&tags, "one", Some("topic"))
            .await?
    );
    assert!(
        other
            .taggable()
            .has_name(&tags, "one", Some("topic"))
            .await?
    );
    assert_eq!(
        owner
            .taggable()
            .detach_names(&tags, &["missing", "three"], Some("topic"))
            .await?,
        1
    );
    assert_eq!(owner.taggable().tags_with_type(None).count().await?, 1);
    assert_eq!(Tag::query().count().await?, 4);
    let before = Tag::query().count().await?;
    assert!(
        owner
            .taggable()
            .sync_names_with_type(&tags, &["created then rolled back", ""], None)
            .await
            .is_err()
    );
    assert_eq!(Tag::query().count().await?, before);
    assert!(owner.taggable().has_name(&tags, "one", None).await?);
    Ok(())
}

#[laravel::test(app = application)]
async fn any_type_filters_require_all_matching_tags_and_preserve_outer_filters()
-> laravel::Result<()> {
    let tags = Tags::new("en")?;
    let a = tags.find_or_create("shared", None).await?;
    let b = tags.find_or_create("shared", Some("topic")).await?;
    let c = tags.find_or_create("other", Some("topic")).await?;
    let first = post("both").await?;
    let second = post("one").await?;
    let empty = post("empty").await?;
    first.taggable().attach(&[a.id, b.id, c.id]).await?;
    second.taggable().attach(&[a.id]).await?;
    Taggable::new("video", empty.id)
        .attach(&[a.id, b.id, c.id])
        .await?;
    assert_eq!(
        Post::query()
            .with_any_tag_names_of_any_type(&tags, &["shared", "missing"])
            .count()
            .await?,
        2
    );
    assert_eq!(
        Post::query()
            .with_all_tag_names_of_any_type(&tags, &["shared", "other"])
            .get()
            .await?
            .iter()
            .map(|post| post.id)
            .collect::<Vec<_>>(),
        [first.id]
    );
    assert_eq!(
        Post::query()
            .filter(Post::title.eq("one"))
            .with_all_tag_names_of_any_type(&tags, &["shared"])
            .count()
            .await?,
        0
    );
    assert_eq!(
        Post::query()
            .with_all_tag_names_of_any_type(&tags, &["missing"])
            .count()
            .await?,
        0
    );
    assert_eq!(
        Post::query()
            .with_all_tag_names_of_any_type(&tags, &[])
            .count()
            .await?,
        3
    );
    assert_eq!(
        Post::query()
            .with_any_tag_names_of_any_type(&tags, &[])
            .count()
            .await?,
        0
    );
    Ok(())
}

#[laravel::test(app = application)]
async fn native_model_delete_cleans_only_its_own_assignments(
    app: Application,
) -> laravel::Result<()> {
    let tags = Tags::new("en")?;
    let owner = post("first").await?;
    let other = post("second").await?;
    let tag = tags.find_or_create("shared", None).await?;
    owner.taggable().attach(&[tag.id]).await?;
    other.taggable().attach(&[tag.id]).await?;
    Taggable::new("video", owner.id).attach(&[tag.id]).await?;
    let id = owner.id;
    owner.delete().await?;
    app.assert_database_missing(
        "taggables",
        serde_json::json!({"taggable_id":id, "taggable_type":"post"}),
    )
    .await;
    assert!(other.taggable().has_tag(tag.id).await?);
    assert!(Taggable::new("video", id).has_tag(tag.id).await?);
    assert_eq!(Tag::query().count().await?, 1);
    post("no tags").await?.delete().await?;
    Ok(())
}

#[laravel::test(app = application)]
async fn translated_tags_expose_requested_locale_without_rewriting_json() -> laravel::Result<()> {
    let owner = post("Translated").await?;
    let en = Tags::new("en")?;
    let tag = en
        .create(serde_json::json!({"en":"My Tag", "fr":"Mon tag"}), None)
        .await?;
    owner.taggable().attach(&[tag.id]).await?;
    let translated = owner.taggable().translated(&Tags::new("fr")?).await?;
    assert_eq!(translated[0].name_translated.as_deref(), Some("Mon tag"));
    assert_eq!(translated[0].slug_translated.as_deref(), Some("mon-tag"));
    assert_eq!(translated[0].tag.name.0["en"], "My Tag");
    assert_eq!(
        owner.taggable().translated(&Tags::new("es")?).await?[0].name_translated,
        None
    );
    assert_eq!(Tag::find_or_fail(tag.id).await?.name.0, tag.name.0);
    Ok(())
}
