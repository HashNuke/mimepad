use crate::{library::policy::Permission, notes::Notebook};
use anyhow::Result;
use rusqlite::params;

pub(super) fn store(repo: &Notebook, digest: &[u8], mime: &str, bytes: &[u8]) -> Result<i64> {
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    repo.authorize(&tx, Permission::Edit)?;
    let id=tx.query_row("INSERT INTO attachments(workspace_id,digest,mime_type,bytes) VALUES(?,?,?,?)
 ON CONFLICT(workspace_id,digest) DO UPDATE SET unused_since=CASE WHEN unused_since IS NOT NULL THEN unixepoch() END RETURNING id",
 params![repo.workspace_id,digest,mime,bytes],|r|r.get(0))?;
    tx.commit()?;
    Ok(id)
}
pub(super) fn fetch(repo: &Notebook, id: i64) -> Result<(String, Vec<u8>)> {
    let mut db = repo.connect()?;
    let tx = db.transaction()?;
    let role = repo.authorize(&tx, Permission::Read)?;
    Ok(tx.query_row(
        "SELECT mime_type,bytes FROM attachments WHERE workspace_id=?1 AND id=?2 AND (
          ?3 OR EXISTS(SELECT 1 FROM note_attachments a JOIN notes n ON n.id=a.note_id
            WHERE a.workspace_id=?1 AND a.attachment_id=?2 AND n.trash_id IS NULL)
          OR EXISTS(SELECT 1 FROM drawing_attachments a JOIN drawings d ON d.id=a.drawing_id
            WHERE a.workspace_id=?1 AND a.attachment_id=?2 AND d.trash_id IS NULL))",
        params![repo.workspace_id, id, role >= Permission::Edit],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

use rusqlite::Connection;
pub(super) fn note_refs(
    db: &Connection,
    user: i64,
    id: i64,
    ids: &std::collections::BTreeSet<i64>,
) -> Result<()> {
    db.execute(
        "DELETE FROM note_attachments WHERE workspace_id=? AND note_id=?",
        [user, id],
    )?;
    let mut add = db.prepare(
        "INSERT INTO note_attachments(workspace_id,note_id,attachment_id)
 SELECT workspace_id,?1,id FROM attachments WHERE workspace_id=?2 AND id=?3",
    )?;
    for attachment in ids {
        add.execute([id, user, *attachment])?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE workspace_id=? AND id IN (SELECT attachment_id FROM note_attachments WHERE workspace_id=?1 AND note_id=?2)",[user,id])?;
    Ok(())
}
pub(super) fn drawing_refs(
    db: &Connection,
    user: i64,
    id: i64,
    files: &std::collections::BTreeMap<&str, i64>,
) -> Result<()> {
    db.execute(
        "DELETE FROM drawing_attachments WHERE workspace_id=? AND drawing_id=?",
        [user, id],
    )?;
    for (file, attachment) in files {
        db.execute("INSERT INTO drawing_attachments(workspace_id,drawing_id,file_id,attachment_id) VALUES(?,?,?,?)",params![user,id,file,attachment])?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE workspace_id=? AND id IN (SELECT attachment_id FROM drawing_attachments WHERE workspace_id=?1 AND drawing_id=?2)",[user,id])?;
    Ok(())
}

pub(crate) fn sweep(db: &mut Connection, retention: i64) -> Result<usize> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE attachments AS a SET unused_since=unixepoch() WHERE unused_since IS NULL
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)",
        [],
    )?;
    let count=tx.execute("DELETE FROM attachments WHERE id IN (SELECT id FROM attachments AS a WHERE unused_since<=unixepoch()-?
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id) LIMIT 100)",[retention])?;
    tx.commit()?;
    Ok(count)
}
