use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        // Don't make documents that already expired under the 30-day policy visible again.
        "DELETE FROM trash WHERE deleted_at<=unixepoch()-2592000",
        "ALTER TABLE oauth_grants ADD COLUMN access_mode TEXT NOT NULL DEFAULT 'personal'
            CHECK(access_mode IN ('personal','selected','all'))",
        "ALTER TABLE oauth_grants ADD COLUMN connected_at INTEGER",
        "ALTER TABLE oauth_grants ADD COLUMN connection_id TEXT",
        "ALTER TABLE oauth_grants ADD COLUMN logo BLOB",
        "CREATE UNIQUE INDEX public_connection ON oauth_grants(connection_id)",
        "UPDATE oauth_grants SET connection_id=lower(hex(randomblob(16)))",
        "CREATE TRIGGER identify_connection AFTER INSERT ON oauth_grants
            BEGIN UPDATE oauth_grants SET connection_id=lower(hex(randomblob(16))),connected_at=unixepoch() WHERE id=NEW.id; END",
        // Membership loss disables access but must never erase the folder restriction.
        "CREATE TABLE grant_workspaces (
            grant_id INTEGER NOT NULL REFERENCES oauth_grants(id) ON DELETE CASCADE,
            workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            all_folders INTEGER NOT NULL CHECK(all_folders IN (0,1)),
            PRIMARY KEY(grant_id,workspace_id)
        ) WITHOUT ROWID",
        "CREATE TABLE grant_folders (
            grant_id INTEGER NOT NULL, workspace_id INTEGER NOT NULL, identity TEXT NOT NULL,
            PRIMARY KEY(grant_id,workspace_id,identity),
            FOREIGN KEY(grant_id,workspace_id) REFERENCES grant_workspaces(grant_id,workspace_id) ON DELETE CASCADE
        ) WITHOUT ROWID",
        "CREATE INDEX selected_identity ON grant_folders(workspace_id,identity)",
        "CREATE TRIGGER forget_empty_folder AFTER DELETE ON folders
            WHEN NOT EXISTS(SELECT 1 FROM trash WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            BEGIN DELETE FROM grant_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity; END",
        "CREATE TRIGGER forget_purged_folder AFTER DELETE ON trash
            WHEN NOT EXISTS(SELECT 1 FROM folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
             AND NOT EXISTS(SELECT 1 FROM trash WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity)
            BEGIN DELETE FROM grant_folders WHERE workspace_id=OLD.workspace_id AND identity=OLD.identity; END",
        "CREATE TABLE grant_uploads (
            grant_id INTEGER NOT NULL REFERENCES oauth_grants(id) ON DELETE CASCADE,
            workspace_id INTEGER NOT NULL, attachment_id INTEGER NOT NULL,
            PRIMARY KEY(grant_id,workspace_id,attachment_id),
            FOREIGN KEY(workspace_id,attachment_id) REFERENCES attachments(workspace_id,id) ON DELETE CASCADE
        ) WITHOUT ROWID",
        "CREATE VIEW permitted_workspaces AS
            SELECT g.user_id,g.id AS grant_id,g.connection_id,w.id AS workspace_id,w.name,w.slug,m.role,
                   CASE WHEN g.access_mode='selected' THEN s.all_folders ELSE 1 END AS all_folders
            FROM oauth_grants g JOIN memberships m ON m.user_id=g.user_id
            JOIN workspaces w ON w.id=m.workspace_id
            LEFT JOIN grant_workspaces s ON s.grant_id=g.id AND s.workspace_id=w.id
            WHERE g.access_mode='all' OR (g.access_mode='personal' AND w.personal_owner=g.user_id)
                OR (g.access_mode='selected' AND s.workspace_id IS NOT NULL)",
        "PRAGMA user_version=12",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
