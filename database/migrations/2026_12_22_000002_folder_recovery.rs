use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        // One snapshot per removed folder, never one per document or path.
        "CREATE TABLE removed_folders(
           workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
           identity TEXT NOT NULL,parent TEXT,label TEXT NOT NULL,color TEXT NOT NULL,
           PRIMARY KEY(workspace_id,identity)
         ) WITHOUT ROWID",
        "CREATE INDEX removed_children ON removed_folders(workspace_id,parent)",
        "DROP TRIGGER forget_empty_folder",
        "DROP TRIGGER forget_purged_folder",
        "CREATE TRIGGER forget_empty_folder AFTER DELETE ON folders
            WHEN NOT EXISTS(SELECT 1 FROM removed_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            BEGIN DELETE FROM grant_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity; END",
        "CREATE TRIGGER forget_removed_grant AFTER DELETE ON removed_folders
            WHEN NOT EXISTS(SELECT 1 FROM folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            BEGIN DELETE FROM grant_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity; END",
        // The last document to leave Trash releases its folder and every
        // now-empty ancestor. Stop at a live folder or another recovery path.
        "CREATE TRIGGER forget_purged_folder AFTER DELETE ON trash
           WHEN NOT EXISTS(SELECT 1 FROM trash WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            AND NOT EXISTS(SELECT 1 FROM folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            AND NOT EXISTS(SELECT 1 FROM removed_folders WHERE workspace_id=OLD.workspace_id AND parent=OLD.identity)
           BEGIN
             DELETE FROM removed_folders WHERE workspace_id=OLD.workspace_id AND identity IN (
                WITH RECURSIVE gone(id,parent) AS (
                  SELECT identity,parent FROM removed_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity
                  UNION ALL SELECT p.identity,p.parent FROM gone g JOIN removed_folders p
                    ON p.workspace_id=OLD.workspace_id AND p.identity=g.parent
                    WHERE NOT EXISTS(SELECT 1 FROM trash t WHERE t.workspace_id=OLD.workspace_id AND t.identity=p.identity)
                    AND NOT EXISTS(SELECT 1 FROM removed_folders s WHERE s.workspace_id=OLD.workspace_id AND s.parent=p.identity AND s.identity<>g.id))
                SELECT id FROM gone);
             DELETE FROM grant_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity;
           END",
        "CREATE TRIGGER forget_restored AFTER INSERT ON folders WHEN NEW.identity IS NOT NULL
           BEGIN UPDATE trash SET folder=coalesce(NEW.label,NEW.name) WHERE workspace_id=NEW.workspace_id AND identity=NEW.identity;
           DELETE FROM removed_folders WHERE workspace_id=NEW.workspace_id AND identity=NEW.identity; END",
        "CREATE VIEW recovery_folders AS
            SELECT workspace_id,identity,parent,coalesce(label,name) label,color FROM folders
            UNION ALL SELECT workspace_id,identity,parent,label,color FROM removed_folders",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
