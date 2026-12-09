use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await?;
    tx.schema().create("posts", |table| {
        table.id();
        table.string("title");
        table.boolean("published");
        table.boolean("archived");
        table.boolean("original_content");
    }).await
}
