use crate::storage::Session;
use crate::storage::bind;
use crate::{library::policy::Permission, notes::Notebook};
use anyhow::Result;

pub(super) fn store(repo: &Notebook, digest: &[u8], mime: &str, bytes: &[u8]) -> Result<i64> {
    let db = repo.connect()?;
    let tx = db.write()?;
    repo.authorize(&tx, Permission::Edit)?;
    repo.upload_destination(&tx)?;
    let id:i64=tx.one("INSERT INTO attachments(workspace_id,digest,mime_type,bytes) VALUES(?,?,?,?)
 ON CONFLICT(workspace_id,digest) DO UPDATE SET unused_since=CASE WHEN unused_since IS NOT NULL THEN unixepoch() END RETURNING id",bind![repo.workspace_id,digest,mime,bytes])?;
    if let Some(connection) = repo.access.as_ref().and_then(|a| a.connection_id.as_ref()) {
        tx.execute("INSERT OR IGNORE INTO grant_uploads SELECT id,?1,?2 FROM oauth_grants WHERE connection_id=?3 AND user_id=?4
            AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE attachment_id=?2)
            AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE attachment_id=?2)",bind![repo.workspace_id,id,connection,repo.actor])?;
        check_reference(repo, &tx, id, true)?;
    }
    tx.commit()?;
    Ok(id)
}
pub(super) fn fetch(repo: &Notebook, id: i64) -> Result<(String, Vec<u8>)> {
    let db = repo.connect()?;
    let tx = db.transaction()?;
    let (role, _) = repo.authorize(&tx, Permission::Read)?;
    if role == Permission::Read || repo.access.is_some() {
        check_reference(repo, &tx, id, role >= Permission::Edit)?;
    }
    Ok(tx.one(
        "SELECT mime_type,bytes FROM attachments WHERE workspace_id=? AND id=?",
        bind![repo.workspace_id, id],
    )?)
}

pub(super) fn check_reference(
    repo: &Notebook,
    db: &Session,
    id: i64,
    can_upload: bool,
) -> Result<()> {
    let connection = repo
        .access
        .as_ref()
        .and_then(|a| a.connection_id.as_deref());
    // An external issuer represents the single Personal notebook owner.
    if connection.is_none() && can_upload {
        return Ok(());
    }
    let allowed:bool=db.one("SELECT
        EXISTS(SELECT 1 FROM note_attachments a JOIN notes n ON n.id=a.note_id
            JOIN visible_folders f ON f.workspace_id=n.workspace_id AND f.name=n.folder
            WHERE a.workspace_id=?1 AND a.attachment_id=?2 AND n.trash_id IS NULL)
        OR EXISTS(SELECT 1 FROM drawing_attachments a JOIN drawings d ON d.id=a.drawing_id
            JOIN visible_folders f ON f.workspace_id=d.workspace_id AND f.name=d.folder
            WHERE a.workspace_id=?1 AND a.attachment_id=?2 AND d.trash_id IS NULL)
        OR (?4 AND EXISTS(SELECT 1 FROM grant_uploads u JOIN oauth_grants g ON g.id=u.grant_id
             WHERE u.workspace_id=?1 AND u.attachment_id=?2 AND g.connection_id=?3)
            AND (NOT EXISTS(SELECT 1 FROM folder_limit) OR EXISTS(SELECT 1 FROM visible_folders WHERE workspace_id=?1)))",bind![repo.workspace_id,id,connection,can_upload])?;
    anyhow::ensure!(allowed, "image unavailable");
    Ok(())
}

pub(super) fn note_refs(
    db: &Session,
    user: i64,
    id: i64,
    ids: &std::collections::BTreeSet<i64>,
) -> Result<()> {
    db.execute(
        "DELETE FROM note_attachments WHERE workspace_id=? AND note_id=?",
        bind![user, id],
    )?;
    add_note_refs(db, user, id, ids)
}

pub(super) fn add_note_refs(
    db: &Session,
    user: i64,
    id: i64,
    ids: &std::collections::BTreeSet<i64>,
) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let add = "INSERT INTO note_attachments(workspace_id,note_id,attachment_id)
 SELECT workspace_id,?1,id FROM attachments WHERE workspace_id=?2 AND id=?3";
    for attachment in ids {
        db.execute(add, bind![id, user, *attachment])?;
        db.execute(
            "DELETE FROM grant_uploads WHERE workspace_id=? AND attachment_id=?",
            bind![user, *attachment],
        )?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE workspace_id=? AND id IN (SELECT attachment_id FROM note_attachments WHERE workspace_id=?1 AND note_id=?2)",bind![user,id])?;
    Ok(())
}
pub(super) fn drawing_refs(
    db: &Session,
    user: i64,
    id: i64,
    files: &std::collections::BTreeMap<&str, i64>,
) -> Result<()> {
    db.execute(
        "DELETE FROM drawing_attachments WHERE workspace_id=? AND drawing_id=?",
        bind![user, id],
    )?;
    if files.is_empty() {
        return Ok(());
    }
    for (file, attachment) in files {
        db.execute(
            "DELETE FROM grant_uploads WHERE workspace_id=? AND attachment_id=?",
            bind![user, *attachment],
        )?;
        db.execute("INSERT INTO drawing_attachments(workspace_id,drawing_id,file_id,attachment_id) VALUES(?,?,?,?)",bind![user,id,*file,attachment])?;
    }
    db.execute("UPDATE attachments SET unused_since=NULL WHERE workspace_id=? AND id IN (SELECT attachment_id FROM drawing_attachments WHERE workspace_id=?1 AND drawing_id=?2)",bind![user,id])?;
    Ok(())
}

pub(crate) fn sweep(db: &mut Session, retention: i64) -> Result<usize> {
    let tx = db.write()?;
    tx.execute(
        "UPDATE attachments AS a SET unused_since=unixepoch() WHERE unused_since IS NULL
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)",
        [],
    )?;
    let count=tx.all::<i64>("DELETE FROM attachments WHERE id IN (SELECT id FROM attachments AS a WHERE unused_since<=unixepoch()-?
 AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE workspace_id=a.workspace_id AND attachment_id=a.id) LIMIT 100) RETURNING id",bind![retention])?.len();
    tx.commit()?;
    Ok(count)
}
