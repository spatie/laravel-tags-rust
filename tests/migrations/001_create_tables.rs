use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await?;
    tx.schema().create("posts", |table| {
        table.id();
        table.string("title");
        table.boolean("published");
        table.boolean("archived");
        table.boolean("original_content");
    }).await
}
