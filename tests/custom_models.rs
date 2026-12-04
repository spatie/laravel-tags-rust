//! Custom model and pivot scenarios, using native framework types throughout.
use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, Builder, Json, sqlx::sqlite::SqliteConnectOptions};
use laravel::model::{
    Changes, Column, Draft, Hooks, MorphKey, MorphToMany, create, join_row, joined, model, morph,
};
use serde_json::{Value, json};
use spatie_tags::spatie_translatable::{HasTranslations, Translatable};
use spatie_tags::{Config, HasTags, TagModel, TagQuery, Tags};

#[model(table = "labels", connection = "tags", hooks)]
struct Label {
    #[key]
    pub code: i64,
    pub name: Json<Value>,
    pub slug: Json<Value>,
    pub r#type: Option<String>,
    pub order_column: Option<i32>,
    pub description: Json<Value>,
}

impl TagModel for Label {
    const NAME: Column<Self, Json<Value>> = Self::name;
    const SLUG: Column<Self, Json<Value>> = Self::slug;
    const TYPE: Column<Self, Option<String>> = Self::r#type;
    const ORDER: Column<Self, Option<i32>> = Self::order_column;

    fn query() -> Builder<Self> {
        Self::query()
    }

    async fn create_tag(names: Value, tag_type: Option<&str>) -> laravel::Result<Self> {
        Self::create()
            .name(Json(names))
            .slug(Json(json!({})))
            .r#type(tag_type.map(str::to_owned))
            .order_column(None::<i32>)
            .description(Json(json!({"es":"Esto es un tag"})))
            .await
    }
}

impl Hooks for Label {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        spatie_tags::model::creating(draft).await
    }
    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        spatie_tags::model::updating(self, changes).await
    }
}

impl HasTranslations for Label {
    const TRANSLATABLE: &'static [&'static str] = &["name", "slug", "description"];
    fn translation_attribute(&self, column: &str) -> Option<&Value> {
        match column {
            "name" => Some(&self.name.0),
            "slug" => Some(&self.slug.0),
            "description" => Some(&self.description.0),
            _ => None,
        }
    }
    fn translation_attribute_mut(
        &mut self,
        column: &str,
    ) -> spatie_tags::spatie_translatable::Result<&mut Value> {
        match column {
            "name" => Ok(&mut self.name.0),
            "slug" => Ok(&mut self.slug.0),
            "description" => Ok(&mut self.description.0),
            _ => Err(spatie_tags::spatie_translatable::Error::UnknownColumn(
                column.into(),
            )),
        }
    }
}

#[morph]
enum Owner {
    Article(Article),
}

#[join_row(table = "label_links")]
struct LabelLink {
    pub owner: MorphKey<Owner>,
    #[default]
    pub pinned: bool,
}

#[model(morph = "article", connection = "tags")]
struct Article {
    pub id: i64,
    pub title: String,
    #[morph_to_many(LabelLink::owner, related_join_key = "tag_id")]
    pub labels: MorphToMany<Label, LabelLink>,
}

impl HasTags for Article {
    type Tag = Label;
}

fn application() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("TAGS_TABLE", "label_links")
        .with_env("TAGS_MORPH_NAME", "owner")
        .with_providers(|providers| {
            providers.add(spatie_tags::service_provider());
        })
        .with_config(|config, _| {
            // RefreshDatabase round-trips this filename through a URL on Windows too.
            let filename =
                concat!(env!("CARGO_MANIFEST_DIR"), "/tags-custom-models").replace('\\', "/");
            let mut decoy = ConnectionConfig::sqlite(
                SqliteConnectOptions::new()
                    .filename(filename)
                    .in_memory(true),
            );
            decoy.max_connections = 1;
            let mut connection = std::env::var("TEST_DATABASE_URL")
                .map_or_else(|_| decoy.clone(), ConnectionConfig::new);
            connection.max_connections = 1;
            config.database.default = "tags".into();
            config.database.add_connection("tags", connection);
            config.database.add_connection("decoy", decoy);
            config.section_mut::<Config>().slugger =
                |name, locale| format!("{locale}-{}", name.replace(' ', "_").to_lowercase());
        })
        .with_events(|events, _| spatie_tags::listen::<Article>(events))
        .with_migrations(laravel_rust_database_macros::migrations!(
            "tests/custom_migrations"
        ))
        .refresh_database()
        .create()
}

#[laravel::test(app = application)]
async fn custom_model_owns_creation_translations_keys_slugging_and_queries() -> laravel::Result<()>
{
    db::manager().set_default_connection("decoy");
    let tags = Tags::for_model::<Label>("en")?;
    let owner = Article::create().title("Custom").await?;
    let resolved = owner
        .taggable()
        .attach_names(&tags, &["Some Tag"], Some("topic"))
        .await?;
    let mut label = Label::find_or_fail(resolved[0].code).await?;
    assert_eq!(label.slug.0["en"], "en-some_tag");
    let settings = Translatable {
        locale: "es".into(),
        ..Default::default()
    };
    assert_eq!(
        label.translations(&settings).get_attribute("description")?,
        json!("Esto es un tag")
    );
    {
        let events = laravel::event::fake();
        tags.rename(&mut label, "Changed Name").await?;
        events.assert_dispatched_where::<spatie_tags::spatie_translatable::TranslationHasBeenSetEvent>(|event| {
            event.key == "name" && event.locale == "en" && event.new_value == json!("Changed Name")
        });
    }
    assert_eq!(
        Label::find_or_fail(label.code).await?.slug.0["en"],
        "en-changed_name"
    );
    assert!(
        owner
            .taggable()
            .has_name(&tags, "en-changed_name", Some("topic"))
            .await?
    );
    assert_eq!(
        Article::query()
            .with_all_tag_names(&tags, &["Changed Name"], Some("topic"))
            .get()
            .await?[0]
            .id,
        owner.id
    );
    Tags::<Label>::set_order(&[label.code]).await?;
    assert_eq!(Tags::<Label>::types().await?, ["topic"]);
    assert_eq!(
        owner.taggable().tags().get().await?[0].description.0["es"],
        "Esto es un tag"
    );
    assert!(
        owner
            .taggable()
            .sync_names_with_type(&tags, &["Must roll back", ""], Some("topic"))
            .await
            .is_err()
    );
    assert_eq!(Label::query().count().await?, 1);
    assert!(owner.taggable().has_tag(label.code).await?);
    let id = owner.id;
    owner.delete().await?;
    assert_eq!(
        db::table("label_links")
            .connection("tags")
            .filter(db::col("owner_id").eq(id))
            .count()
            .await?,
        0
    );
    assert_eq!(Label::query().count().await?, 1);
    Ok(())
}

#[laravel::test(app = application)]
async fn native_nested_creation_attaches_tags_and_rolls_back_invalid_names() -> laravel::Result<()>
{
    db::manager().set_default_connection("decoy");
    let owner = create!(Article {
        title: "Created with tags",
        labels: [Label {
            name: Json(json!({"en":"Nested"})),
            slug: Json(json!({})),
            r#type: None::<String>,
            order_column: None::<i32>,
            description: Json(json!({"en":"Custom field"})),
        }],
    })
    .await?;
    assert_eq!(
        owner.taggable().tags().get().await?[0].slug.0["en"],
        "en-nested"
    );
    assert!(
        create!(Article {
            title: "Must roll back",
            labels: [Label {
                name: Json(json!({"en":""})),
                slug: Json(json!({})),
                r#type: None::<String>,
                order_column: None::<i32>,
                description: Json(json!({})),
            }],
        })
        .await
        .is_err()
    );
    assert_eq!(Article::query().count().await?, 1);
    assert_eq!(Label::query().count().await?, 1);
    Ok(())
}

#[laravel::test(app = application)]
async fn native_custom_pivot_retains_extra_options_and_package_queries_see_it()
-> laravel::Result<()> {
    db::manager().set_default_connection("decoy");
    let tags = Tags::for_model::<Label>("fr")?;
    let owner = Article::create().title("Pinned").await?;
    let label = tags.find_or_create("Mon tag", None).await?;
    owner
        .labels()
        .attach((&label, joined!(LabelLink { pinned: true })))
        .await?;
    let loaded = Article::query()
        .with(Article::labels)
        .find_or_fail(owner.id)
        .await?;
    assert!(loaded.labels[0].join.pinned);
    assert_eq!(loaded.labels[0].code, label.code);
    assert_eq!(
        owner
            .labels()
            .query()
            .filter(LabelLink::pinned.eq(true))
            .count()
            .await?,
        1
    );
    assert!(owner.taggable().has_name(&tags, "fr-mon_tag", None).await?);
    assert_eq!(
        Article::query()
            .with_any_tags(&[label.code])
            .count()
            .await?,
        1
    );
    owner.taggable().sync_with_type(&[label.code], None).await?;
    assert!(
        Article::query()
            .with(Article::labels)
            .find_or_fail(owner.id)
            .await?
            .labels[0]
            .join
            .pinned
    );
    label.delete().await?;
    assert_eq!(
        db::table("label_links").connection("tags").count().await?,
        0
    );
    Ok(())
}
