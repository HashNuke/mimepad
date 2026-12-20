use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE invitations(
           token TEXT PRIMARY KEY NOT NULL,
           workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
           sender INTEGER NOT NULL REFERENCES users(id),
           username TEXT, recipient INTEGER REFERENCES users(id),
           role TEXT NOT NULL CHECK(role IN ('admin','editor','viewer')),
           created INTEGER NOT NULL DEFAULT (unixepoch()), UNIQUE(workspace_id,username), UNIQUE(workspace_id,recipient)
        )",
        "CREATE TRIGGER shared_invites BEFORE INSERT ON invitations
         WHEN NOT EXISTS(SELECT 1 FROM workspaces w JOIN memberships m ON m.workspace_id=w.id
             WHERE w.id=NEW.workspace_id AND personal_owner IS NULL AND m.user_id=NEW.sender AND role='admin')
         BEGIN SELECT RAISE(ABORT,'unavailable'); END",
        "CREATE TRIGGER fixed_invite BEFORE UPDATE OF workspace_id,sender,role,username,token,created ON invitations
         BEGIN SELECT RAISE(ABORT,'immutable'); END",
        "CREATE TRIGGER revoke_departed AFTER DELETE ON memberships
         BEGIN DELETE FROM invitations WHERE workspace_id=OLD.workspace_id AND sender=OLD.user_id; END",
        "CREATE TRIGGER revoke_demoted AFTER UPDATE OF role ON memberships WHEN NEW.role<>'admin'
         BEGIN DELETE FROM invitations WHERE workspace_id=OLD.workspace_id AND sender=OLD.user_id; END",
        "CREATE TABLE slug_attempts(user_id INTEGER NOT NULL REFERENCES users(id), attempted INTEGER NOT NULL DEFAULT(unixepoch()))",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
