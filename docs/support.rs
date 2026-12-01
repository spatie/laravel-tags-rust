use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::model;
use spatie_tags::HasTags;

#[model(morph = "App\\Models\\Post")]
pub struct Post {
    pub id: i64,
    pub title: String,
}

impl HasTags for Post { type Tag = spatie_tags::Tag; }

pub fn application() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create()
}

pub async fn migrate() -> laravel::Result<()> {
    db::transaction(async |tx| {
        spatie_tags::migrate(tx).await?;
        tx.schema().create("posts", |table| {
            table.id();
            table.string("title");
        }).await
    }).await
}
