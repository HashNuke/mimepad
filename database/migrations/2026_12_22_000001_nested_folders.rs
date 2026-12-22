use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        // Keep the existing flat MCP key and document FKs. Only nested folders
        // need a separate display label. Parent references use stable identities.
        "ALTER TABLE folders ADD COLUMN parent TEXT",
        "ALTER TABLE folders ADD COLUMN label TEXT CHECK((parent IS NULL)=(label IS NULL))",
        "CREATE UNIQUE INDEX folder_children ON folders(workspace_id,parent,label)",
        "CREATE TRIGGER require_parent BEFORE INSERT ON folders WHEN NEW.parent IS NOT NULL
         AND NOT EXISTS(SELECT 1 FROM folders WHERE workspace_id=NEW.workspace_id AND identity=NEW.parent)
         BEGIN SELECT RAISE(ABORT,'missing parent'); END",
        "CREATE TRIGGER validate_parent BEFORE UPDATE OF parent ON folders WHEN NEW.parent IS NOT NULL
         BEGIN
           SELECT RAISE(ABORT,'invalid parent') WHERE NOT EXISTS(
             SELECT 1 FROM folders WHERE workspace_id=NEW.workspace_id AND identity=NEW.parent)
           OR EXISTS(WITH RECURSIVE ancestors(id) AS (
             SELECT NEW.parent UNION ALL SELECT f.parent FROM folders f JOIN ancestors a
               ON f.workspace_id=NEW.workspace_id AND f.identity=a.id WHERE f.parent IS NOT NULL)
             SELECT 1 FROM ancestors WHERE id=NEW.identity);
         END",
        "CREATE TRIGGER require_leaf BEFORE DELETE ON folders
            WHEN EXISTS(SELECT 1 FROM folders WHERE workspace_id=OLD.workspace_id AND parent=OLD.identity)
            BEGIN SELECT RAISE(ABORT,'folder has children'); END",
        "CREATE INDEX recent_notes ON notes(workspace_id,updated_at DESC,id DESC) WHERE trash_id IS NULL",
        "CREATE INDEX recent_drawings ON drawings(workspace_id,updated_at DESC,id DESC) WHERE trash_id IS NULL",
        "PRAGMA user_version=13",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
