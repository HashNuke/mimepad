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
