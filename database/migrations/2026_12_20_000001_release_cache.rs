use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE TABLE release_cache (
        id INTEGER PRIMARY KEY CHECK(id=1),
        attempted INTEGER NOT NULL,
        tag TEXT
    )").statement().await?;
    Ok(())
}
