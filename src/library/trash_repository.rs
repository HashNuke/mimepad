use super::{Kind, RETENTION, repository::Store};
use anyhow::{Result, ensure};
use rusqlite::{Connection, TransactionBehavior, params};
use serde_json::{Value, json};

impl Store<'_> {
    pub fn has_folder(&self, folder: &str) -> Result<bool> {
        Ok(self.tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE workspace_id=? AND name=?)",
            params![self.workspace, folder],
            |r| r.get(0),
        )?)
    }
    pub fn document_folder(&self, kind: Kind, id: i64) -> Result<String> {
        let sql = match kind {
            Kind::Note => {
                "SELECT folder FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL"
            }
            Kind::Drawing => {
                "SELECT folder FROM drawings WHERE id=? AND workspace_id=? AND trash_id IS NULL"
            }
        };
        Ok(self.tx.query_row(sql, [id, self.workspace], |r| r.get(0))?)
    }
    pub fn discard(&self, folder: &str, target: Option<(Kind, i64)>) -> Result<()> {
        let group: i64 = self.tx.query_row(
            "INSERT INTO trash(workspace_id,folder,color,is_folder,deleted_at)
 SELECT workspace_id,name,color,?,unixepoch() FROM folders WHERE workspace_id=? AND name=? RETURNING id",
            params![target.is_none(), self.workspace, folder],
            |r| r.get(0),
        )?;
        for (kind, sql) in [
            (
                Kind::Note,
                "UPDATE notes SET folder=NULL,trash_id=?1,revision=revision+1 WHERE workspace_id=?2 AND folder=?3 AND (?4 IS NULL OR id=?4)",
            ),
            (
                Kind::Drawing,
                "UPDATE drawings SET folder=NULL,trash_id=?1,revision=revision+1 WHERE workspace_id=?2 AND folder=?3 AND (?4 IS NULL OR id=?4)",
            ),
        ] {
            if target.is_some_and(|(k, _)| k != kind) {
                continue;
            }
            self.tx.execute(
                sql,
                params![group, self.workspace, folder, target.map(|(_, id)| id)],
            )?;
        }
        if target.is_none() {
            self.tx.execute(
                "DELETE FROM folders WHERE workspace_id=? AND name=?",
                params![self.workspace, folder],
            )?;
        }
        Ok(())
    }
    pub fn trash(&self) -> Result<Vec<Value>> {
        let mut entries = Vec::new();
        let mut groups=self.tx.prepare("SELECT id,folder,color,is_folder,(deleted_at+?1-unixepoch()+86399)/86400 FROM trash WHERE workspace_id=?2 AND deleted_at>unixepoch()-?1 ORDER BY id DESC")?;
        let mut docs=self.tx.prepare("SELECT 'note',id,title FROM notes WHERE workspace_id=?1 AND trash_id=?2 UNION ALL SELECT 'drawing',id,title FROM drawings WHERE workspace_id=?1 AND trash_id=?2")?;
        let mut rows = groups.query([RETENTION, self.workspace])?;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            let documents=docs.query_map([self.workspace,id],|r|Ok(json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,i64>(1)?,"title":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            entries.push(json!({"id":id,"folder":row.get::<_,String>(1)?,"color":row.get::<_,String>(2)?,"kind":if row.get::<_,bool>(3)?{"folder"}else{"document"},"daysRemaining":row.get::<_,i64>(4)?,"documents":documents}));
        }
        Ok(entries)
    }
    pub fn recoverable(&self, id: i64) -> Result<(String, String, bool)> {
        Ok(self.tx.query_row("SELECT folder,color,is_folder FROM trash WHERE workspace_id=? AND id=? AND deleted_at>unixepoch()-?",[self.workspace,id,RETENTION],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?)
    }
    pub fn restore(&self, id: i64, folder: &str) -> Result<()> {
        for sql in [
            "UPDATE notes SET folder=?,trash_id=NULL WHERE workspace_id=? AND trash_id=?",
            "UPDATE drawings SET folder=?,trash_id=NULL WHERE workspace_id=? AND trash_id=?",
        ] {
            self.tx.execute(sql, params![folder, self.workspace, id])?;
        }
        self.purge(id)
    }
    pub fn purge(&self, id: i64) -> Result<()> {
        ensure!(
            self.tx.execute(
                "DELETE FROM trash WHERE workspace_id=? AND id=?",
                [self.workspace, id]
            )? == 1,
            "unknown trash entry"
        );
        Ok(())
    }
}

pub(super) fn expire_batch(db: &mut Connection) -> Result<usize> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let count=tx.execute("DELETE FROM trash WHERE (workspace_id,id) IN (SELECT workspace_id,id FROM trash WHERE deleted_at<=unixepoch()-? ORDER BY deleted_at LIMIT 100)",[RETENTION])?;
    tx.commit()?;
    Ok(count)
}
