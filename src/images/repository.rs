use crate::notes::Notebook;
use anyhow::Result;
use rusqlite::params;

pub(super) fn store(repo: &Notebook, digest: &[u8], mime: &str, bytes: &[u8]) -> Result<i64> {
    Ok(repo.connect()?.query_row("INSERT INTO attachments(user_id,digest,mime_type,bytes) VALUES(?,?,?,?)
 ON CONFLICT(user_id,digest) DO UPDATE SET unused_since=CASE WHEN unused_since IS NOT NULL THEN unixepoch() END RETURNING id",
 params![repo.user_id,digest,mime,bytes],|r|r.get(0))?)
}
pub(super) fn fetch(repo: &Notebook, id: i64) -> Result<(String, Vec<u8>)> {
    Ok(repo.connect()?.query_row(
        "SELECT mime_type,bytes FROM attachments WHERE user_id=? AND id=?",
        [repo.user_id, id],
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
        "DELETE FROM note_attachments WHERE user_id=? AND note_id=?",
        [user, id],
    )?;
    let mut add = db.prepare(
        "INSERT INTO note_attachments(user_id,note_id,attachment_id)
 SELECT user_id,?1,id FROM attachments WHERE user_id=?2 AND id=?3",
    )?;
    for attachment in ids {
        add.execute([id, user, *attachment])?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE user_id=? AND id IN (SELECT attachment_id FROM note_attachments WHERE user_id=?1 AND note_id=?2)",[user,id])?;
    Ok(())
}
pub(super) fn drawing_refs(
    db: &Connection,
    user: i64,
    id: i64,
    files: &std::collections::BTreeMap<&str, i64>,
) -> Result<()> {
    db.execute(
        "DELETE FROM drawing_attachments WHERE user_id=? AND drawing_id=?",
        [user, id],
    )?;
    for (file, attachment) in files {
        db.execute("INSERT INTO drawing_attachments(user_id,drawing_id,file_id,attachment_id) VALUES(?,?,?,?)",params![user,id,file,attachment])?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE user_id=? AND id IN (SELECT attachment_id FROM drawing_attachments WHERE user_id=?1 AND drawing_id=?2)",[user,id])?;
    Ok(())
}

pub(crate) fn sweep(db: &mut Connection, retention: i64) -> Result<usize> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE attachments AS a SET unused_since=unixepoch() WHERE unused_since IS NULL
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE user_id=a.user_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE user_id=a.user_id AND attachment_id=a.id)",
        [],
    )?;
    let count=tx.execute("DELETE FROM attachments WHERE id IN (SELECT id FROM attachments AS a WHERE unused_since<=unixepoch()-?
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE user_id=a.user_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE user_id=a.user_id AND attachment_id=a.id) LIMIT 100)",[retention])?;
    tx.commit()?;
    Ok(count)
}
