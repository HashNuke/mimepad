use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        // The configured origin is only available to the repository after boot.
        "CREATE TABLE pending_image_index(id INTEGER PRIMARY KEY)",
        "INSERT INTO pending_image_index VALUES(1)",
        "ALTER TABLE folders ADD COLUMN identity TEXT",
        "UPDATE folders SET identity=lower(hex(randomblob(16)))",
        "CREATE UNIQUE INDEX folder_identity ON folders(workspace_id,identity)",
        "CREATE TRIGGER identify_folder AFTER INSERT ON folders WHEN NEW.identity IS NULL
         BEGIN UPDATE folders SET identity=lower(hex(randomblob(16))) WHERE workspace_id=NEW.workspace_id AND name=NEW.name; END",
        "ALTER TABLE trash ADD COLUMN identity TEXT",
        "CREATE INDEX recovery_identity ON trash(workspace_id,identity)",
        "CREATE TRIGGER remember_folder AFTER UPDATE OF name,color ON folders
         BEGIN UPDATE trash SET folder=NEW.name,color=NEW.color WHERE workspace_id=NEW.workspace_id AND identity=NEW.identity; END",
        // Split each group, retaining a common recovery identity even for identical names.
        "CREATE TEMP TABLE split AS SELECT row_number() OVER () + coalesce((SELECT seq FROM sqlite_sequence WHERE name='trash'),0) AS entry,
            kind,doc,trash_id FROM (
            SELECT 'note' AS kind,id AS doc,trash_id FROM notes WHERE trash_id IS NOT NULL
            UNION ALL SELECT 'drawing',id,trash_id FROM drawings WHERE trash_id IS NOT NULL)",
        "CREATE UNIQUE INDEX temp.by_document ON split(kind,doc)",
        "INSERT INTO trash(id,workspace_id,folder,color,is_folder,deleted_at,identity)
            SELECT entry,workspace_id,folder,color,0,deleted_at,'legacy-'||t.id FROM split JOIN trash t ON t.id=trash_id",
        "UPDATE notes SET trash_id=(SELECT entry FROM split WHERE kind='note' AND doc=notes.id) WHERE trash_id IS NOT NULL",
        "UPDATE drawings SET trash_id=(SELECT entry FROM split WHERE kind='drawing' AND doc=drawings.id) WHERE trash_id IS NOT NULL",
        "DELETE FROM trash WHERE identity IS NULL",
        "DROP TABLE temp.split",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
