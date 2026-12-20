use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE favorites (
            workspace_id INTEGER NOT NULL, user_id INTEGER NOT NULL,
            note_id INTEGER, drawing_id INTEGER,
            CHECK ((note_id IS NULL) != (drawing_id IS NULL)),
            UNIQUE(user_id,note_id), UNIQUE(user_id,drawing_id),
            FOREIGN KEY(workspace_id,user_id) REFERENCES memberships(workspace_id,user_id) ON DELETE CASCADE,
            FOREIGN KEY(workspace_id,note_id) REFERENCES notes(workspace_id,id) ON DELETE CASCADE,
            FOREIGN KEY(workspace_id,drawing_id) REFERENCES drawings(workspace_id,id) ON DELETE CASCADE
        )",
        "INSERT INTO favorites SELECT workspace_id,personal_owner,n.id,NULL FROM notes n JOIN workspaces w ON w.id=n.workspace_id WHERE starred AND personal_owner IS NOT NULL",
        "INSERT INTO favorites SELECT workspace_id,personal_owner,NULL,d.id FROM drawings d JOIN workspaces w ON w.id=d.workspace_id WHERE starred AND personal_owner IS NOT NULL",
        "PRAGMA user_version=11",
        "CREATE TRIGGER clear_last_workspace AFTER DELETE ON memberships
          BEGIN UPDATE users SET last_workspace=NULL WHERE id=OLD.user_id AND last_workspace=OLD.workspace_id; END",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
