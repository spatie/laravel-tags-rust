use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("labels", |table| {
            table.big_increments("code");
            table.json("name");
            table.json("slug");
            table.string("type").nullable();
            table.integer("order_column").nullable();
            table.json("description");
        })
        .await?;
    spatie_tags::migrate_assignments::<crate::Label>(tx).await?;
    tx.schema()
        .alter("label_links", |table| {
            table.boolean("pinned").default(false);
        })
        .await?;
    tx.schema()
        .create("articles", |table| {
            table.id();
            table.string("title");
        })
        .await
}
