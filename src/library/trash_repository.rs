use super::{Kind, RETENTION, repository::Store};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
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
        let docs = if let Some(doc) = target {
            vec![doc]
        } else {
            let mut query=self.tx.prepare("SELECT 0,id FROM notes WHERE workspace_id=?1 AND folder=?2 UNION ALL SELECT 1,id FROM drawings WHERE workspace_id=?1 AND folder=?2")?;
            query
                .query_map(params![self.workspace, folder], |r| {
                    Ok((
                        if r.get::<_, bool>(0)? {
                            Kind::Drawing
                        } else {
                            Kind::Note
                        },
                        r.get(1)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (kind, id) in docs {
            let entry:i64=self.tx.query_row("INSERT INTO trash(workspace_id,folder,color,is_folder,deleted_at,identity)
             SELECT workspace_id,name,color,0,unixepoch(),identity FROM folders WHERE workspace_id=? AND name=? RETURNING id",params![self.workspace,folder],|r|r.get(0))?;
            let sql = match kind {
                Kind::Note => {
                    "UPDATE notes SET folder=NULL,trash_id=?,revision=revision+1 WHERE workspace_id=? AND folder=? AND id=?"
                }
                Kind::Drawing => {
                    "UPDATE drawings SET folder=NULL,trash_id=?,revision=revision+1 WHERE workspace_id=? AND folder=? AND id=?"
                }
            };
            ensure!(
                self.tx
                    .execute(sql, params![entry, self.workspace, folder, id])?
                    == 1
            );
        }
        if target.is_none() {
            ensure!(
                self.tx.execute(
                    "DELETE FROM folders WHERE workspace_id=? AND name=?",
                    params![self.workspace, folder]
                )? == 1
            );
        }
        Ok(())
    }
    pub fn trash_count(&self) -> Result<i64> {
        Ok(self.tx.query_row(
            "SELECT count(*) FROM trash WHERE workspace_id=? AND deleted_at>unixepoch()-?",
            [self.workspace, RETENTION],
            |r| r.get(0),
        )?)
    }
    pub fn trash(&self, page: &super::Page) -> Result<Vec<Value>> {
        let mut q=self.tx.prepare("SELECT t.id,t.folder,t.color,t.identity,(deleted_at+?1-unixepoch()+86399)/86400,
            CASE WHEN n.id IS NULL THEN 'drawing' ELSE 'note' END,coalesce(n.id,d.id),coalesce(n.title,d.title),mp_snippet(coalesce(n.content,''),?3),t.deleted_at
            FROM trash t LEFT JOIN notes n ON n.workspace_id=t.workspace_id AND n.trash_id=t.id
            LEFT JOIN drawings d ON d.workspace_id=t.workspace_id AND d.trash_id=t.id
            WHERE t.workspace_id=?2 AND t.deleted_at>unixepoch()-?1 AND (?3='' OR instr(mp_lower(coalesce(n.title,d.title)),?3)>0 OR instr(mp_lower(coalesce(n.content,'')),?3)>0)
            ORDER BY (t.id=?6) DESC, CASE WHEN ?4 THEN mp_lower(coalesce(n.title,d.title)) END,
            CASE WHEN NOT ?4 THEN t.deleted_at END DESC,t.id DESC LIMIT 51 OFFSET ?5")?;
        Ok(q.query_map(params![RETENTION,self.workspace,page.query.trim().to_lowercase(),page.title,page.offset,page.focus],|r| Ok(json!({
            "id":r.get::<_,i64>(0)?,"folder":r.get::<_,String>(1)?,"color":r.get::<_,String>(2)?,"originalFolderId":r.get::<_,String>(3)?,
            "kind":"document","daysRemaining":r.get::<_,i64>(4)?,"deleted":r.get::<_,i64>(9)?*1000,
            "documents":[{"kind":r.get::<_,String>(5)?,"id":r.get::<_,i64>(6)?,"title":r.get::<_,String>(7)?,"snippet":r.get::<_,String>(8)?}]
        })))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn recoverable(&self, id: i64) -> Result<(String, String, String)> {
        Ok(self.tx.query_row("SELECT folder,color,identity FROM trash WHERE workspace_id=? AND id=? AND deleted_at>unixepoch()-?",[self.workspace,id,RETENTION],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?)
    }
    pub fn folder_by_id(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .tx
            .query_row(
                "SELECT name FROM folders WHERE workspace_id=? AND identity=?",
                params![self.workspace, key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn recreate(&self, key: &str, name: &str, color: &str) -> Result<()> {
        self.tx.execute(
            "INSERT INTO folders(workspace_id,name,color,identity) VALUES(?,?,?,?)",
            params![self.workspace, name, color, key],
        )?;
        self.tx.execute(
            "UPDATE trash SET folder=? WHERE workspace_id=? AND identity=?",
            params![name, self.workspace, key],
        )?;
        Ok(())
    }
    pub fn trashed_document(&self, id: i64) -> Result<(Kind, i64)> {
        Ok(self.tx.query_row("SELECT 0,id FROM notes WHERE workspace_id=?1 AND trash_id=?2 UNION ALL SELECT 1,id FROM drawings WHERE workspace_id=?1 AND trash_id=?2",[self.workspace,id],|r|Ok((if r.get::<_,bool>(0)?{Kind::Drawing}else{Kind::Note},r.get(1)?)))?)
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
                "DELETE FROM trash WHERE workspace_id=? AND id=? AND deleted_at>unixepoch()-?",
                [self.workspace, id, RETENTION]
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
