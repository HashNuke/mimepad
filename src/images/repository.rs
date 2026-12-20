use crate::notes::Notebook;
use crate::storage::Session;
use crate::storage::bind;
use anyhow::Result;

use laravel::db::{self, Values, col, table};
use std::collections::{BTreeMap, BTreeSet};

#[laravel::model::model(table = "attachments")]
struct Attachment {
    pub id: i64,
    pub workspace_id: i64,
    pub mime_type: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub unused_since: Option<i64>,
}

pub(super) fn store(
    tx: &Session,
    repo: &Notebook,
    digest: &[u8],
    mime: &str,
    bytes: &[u8],
) -> Result<i64> {
    let id:i64=tx.one("INSERT INTO attachments(workspace_id,digest,mime_type,bytes) VALUES(?,?,?,?)
 ON CONFLICT(workspace_id,digest) DO UPDATE SET unused_since=CASE WHEN unused_since IS NOT NULL THEN unixepoch() END RETURNING id",bind![repo.workspace_id,digest,mime,bytes])?;
    if let Some(connection) = repo.access.as_ref().and_then(|a| a.connection_id.as_ref()) {
        tx.execute("INSERT OR IGNORE INTO grant_uploads SELECT id,?1,?2 FROM oauth_grants WHERE connection_id=?3 AND user_id=?4
            AND NOT EXISTS(SELECT 1 FROM note_attachments WHERE attachment_id=?2)
            AND NOT EXISTS(SELECT 1 FROM drawing_attachments WHERE attachment_id=?2)",bind![repo.workspace_id,id,connection,repo.actor])?;
    }
    Ok(id)
}

pub(super) fn fetch(tx: &Session, workspace: i64, id: i64) -> Result<(String, Vec<u8>)> {
    let file = tx
        .orm(async {
            Attachment::query()
                .filter(Attachment::workspace_id.eq(workspace) & Attachment::id.eq(id))
                .first()
                .await
        })?
        .ok_or(crate::storage::Error::Missing)?;
    Ok((file.mime_type, file.bytes))
}

pub(super) fn check_references(
    repo: &Notebook,
    db: &Session,
    ids: &BTreeSet<i64>,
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
    if ids.is_empty() {
        return Ok(());
    }
    let workspace = repo.workspace_id;
    // A single visibility predicate covers both document kinds and pending uploads.
    let allowed:i64=db.one("SELECT count(*) FROM attachments target
        WHERE workspace_id=?1 AND id IN (SELECT value FROM json_each(?2)) AND (
        EXISTS(SELECT 1 FROM note_attachments a JOIN notes n ON n.id=a.note_id
            JOIN visible_folders f ON f.workspace_id=n.workspace_id AND f.name=n.folder
            WHERE a.workspace_id=?1 AND a.attachment_id=target.id AND n.trash_id IS NULL)
        OR EXISTS(SELECT 1 FROM drawing_attachments a JOIN drawings d ON d.id=a.drawing_id
            JOIN visible_folders f ON f.workspace_id=d.workspace_id AND f.name=d.folder
            WHERE a.workspace_id=?1 AND a.attachment_id=target.id AND d.trash_id IS NULL)
        OR (?4 AND EXISTS(SELECT 1 FROM grant_uploads u JOIN oauth_grants g ON g.id=u.grant_id
             WHERE u.workspace_id=?1 AND u.attachment_id=target.id AND g.connection_id=?3)
            AND (NOT EXISTS(SELECT 1 FROM folder_limit) OR EXISTS(SELECT 1 FROM visible_folders WHERE workspace_id=?1))))",
            bind![workspace,serde_json::to_string(ids)?,connection,can_upload])?;
    anyhow::ensure!(allowed as usize == ids.len(), "image unavailable");
    Ok(())
}

pub(super) fn attached(db: &Session, workspace: i64, id: i64) -> Result<BTreeSet<i64>> {
    Ok(db
        .orm(async {
            table("note_attachments")
                .filter(col("workspace_id").eq(workspace) & col("note_id").eq(id))
                .pluck("attachment_id")
                .await
        })?
        .into_iter()
        .collect())
}

pub(super) fn note_refs(db: &Session, workspace: i64, id: i64, ids: &BTreeSet<i64>) -> Result<()> {
    db.orm(async {
        table("note_attachments")
            .filter(col("workspace_id").eq(workspace) & col("note_id").eq(id))
            .delete()
            .await
    })?;
    add_note_refs(db, workspace, id, ids)
}

fn claim(db: &Session, workspace: i64, ids: &[i64]) -> Result<()> {
    db.orm(async {
        table("grant_uploads")
            .filter(
                col("workspace_id").eq(workspace) & col("attachment_id").is_in(ids.iter().copied()),
            )
            .delete()
            .await?;
        Attachment::query()
            .filter(
                Attachment::workspace_id.eq(workspace) & Attachment::id.is_in(ids.iter().copied()),
            )
            .update()
            .unused_since(None::<i64>)
            .await
    })?;
    Ok(())
}

pub(super) fn add_note_refs(
    db: &Session,
    workspace: i64,
    id: i64,
    ids: &BTreeSet<i64>,
) -> Result<()> {
    for batch in ids.iter().copied().collect::<Vec<_>>().chunks(500) {
        db.orm(async {
            let existing = table("attachments")
                .filter(col("workspace_id").eq(workspace) & col("id").is_in(batch.iter().copied()))
                .select(("workspace_id", db::expr(id), "id"));
            table("note_attachments")
                .insert_using(["workspace_id", "note_id", "attachment_id"], existing)
                .await
        })?;
        claim(db, workspace, batch)?;
    }
    Ok(())
}

pub(super) fn drawing_refs(
    db: &Session,
    workspace: i64,
    id: i64,
    files: &BTreeMap<&str, i64>,
) -> Result<()> {
    db.orm(async {
        table("drawing_attachments")
            .filter(col("workspace_id").eq(workspace) & col("drawing_id").eq(id))
            .delete()
            .await
    })?;
    for batch in files.iter().collect::<Vec<_>>().chunks(200) {
        let rows = batch
            .iter()
            .map(|&(&file, &attachment)| {
                Values::new()
                    .set("workspace_id", workspace)
                    .set("drawing_id", id)
                    .set("file_id", file)
                    .set("attachment_id", attachment)
            })
            .collect::<Vec<_>>();
        db.orm(async { table("drawing_attachments").insert(rows).await })?;
        let ids = batch
            .iter()
            .map(|(_, attachment)| **attachment)
            .collect::<Vec<_>>();
        claim(db, workspace, &ids)?;
    }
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
