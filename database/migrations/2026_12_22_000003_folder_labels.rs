use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Escape the separator and escape character before joining consent paths.
    tx.query("CREATE VIEW grant_labels AS SELECT workspace_id,identity,parent,
       replace(replace(coalesce(label,name),char(92),char(92)||char(92)),'›',char(92)||'›') AS segment
       FROM folders").statement().await?;
    Ok(())
}
