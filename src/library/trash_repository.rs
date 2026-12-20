use super::{Kind, RETENTION, repository::Store};
use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};

impl Store<'_> {
    pub fn has_folder(&self, folder: &str) -> Result<bool> {
        Ok(self.tx.one(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE workspace_id=? AND name=?)",
            bind![self.workspace, folder],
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
        Ok(self.tx.one(sql, bind![id, self.workspace])?)
    }
    pub fn discard(&self, folder: &str, target: Option<(Kind, i64)>) -> Result<()> {
        let docs = if let Some(doc) = target {
            vec![doc]
        } else {
            self.tx.all::<(bool,i64)>("SELECT 0,id FROM notes WHERE workspace_id=?1 AND folder=?2 UNION ALL SELECT 1,id FROM drawings WHERE workspace_id=?1 AND folder=?2",bind![self.workspace,folder])?.into_iter().map(|(drawing,id)|(if drawing{Kind::Drawing}else{Kind::Note},id)).collect()
        };
        for (kind, id) in docs {
            let entry:i64=self.tx.one("INSERT INTO trash(workspace_id,folder,color,is_folder,deleted_at,identity)
             SELECT workspace_id,name,color,0,unixepoch(),identity FROM folders WHERE workspace_id=? AND name=? RETURNING id",bind![self.workspace,folder])?;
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
                    .execute(sql, bind![entry, self.workspace, folder, id])?
                    == 1
            );
        }
        if target.is_none() {
            ensure!(self.tx.exists(
                "DELETE FROM folders WHERE workspace_id=? AND name=? RETURNING 1",
                bind![self.workspace, folder]
            )?);
        }
        Ok(())
    }
    pub fn trash_count(&self) -> Result<i64> {
        Ok(self.tx.one(
            "SELECT count(*) FROM trash WHERE workspace_id=? AND deleted_at>unixepoch()-?",
            bind![self.workspace, RETENTION],
        )?)
    }
    pub fn trash(&self, page: &super::Page) -> Result<Vec<Value>> {
        let mut results = super::repository::Summaries::new(page);
        let (limit, offset) = results.bounds();
        self.tx.each("SELECT t.id,t.folder,t.color,t.identity,(deleted_at+?1-unixepoch()+86399)/86400,
            CASE WHEN n.id IS NULL THEN 'drawing' ELSE 'note' END,coalesce(n.id,d.id),coalesce(n.title,d.title),
            CASE WHEN ?3 AND instr(n.content,char(0))=0 THEN substr(n.content,1,200) ELSE coalesce(n.content,'') END,t.deleted_at
            FROM trash t LEFT JOIN notes n ON n.workspace_id=t.workspace_id AND n.trash_id=t.id
            LEFT JOIN drawings d ON d.workspace_id=t.workspace_id AND d.trash_id=t.id
            WHERE t.workspace_id=?2 AND t.deleted_at>unixepoch()-?1
            ORDER BY (t.id=?6) DESC, CASE WHEN NOT ?4 THEN t.deleted_at END DESC,t.id DESC LIMIT ?7 OFFSET ?5",
            bind![RETENTION,self.workspace,results.term.is_empty(),page.title,offset,page.focus,limit],
            |(id,folder,color,identity,days,kind,doc,title,body,deleted):(i64,String,String,String,i64,String,i64,String,String,i64)|{
                results.push(&title,&body,page.focus==Some(id),|snippet|json!({
                    "id":id,"folder":folder,"color":color,"originalFolderId":identity,
                    "kind":"document","daysRemaining":days,"deleted":deleted*1000,
                    "documents":[{"kind":kind,"id":doc,"title":title,"snippet":snippet}]
                }));
            })?;
        Ok(results.finish())
    }
    pub fn recoverable(&self, id: i64) -> Result<(String, String, String)> {
        Ok(self.tx.one("SELECT folder,color,identity FROM trash WHERE workspace_id=? AND id=? AND deleted_at>unixepoch()-?",bind![self.workspace,id,RETENTION])?)
    }
    pub fn folder_by_id(&self, key: &str) -> Result<Option<String>> {
        Ok(self.tx.optional(
            "SELECT name FROM folders WHERE workspace_id=? AND identity=?",
            bind![self.workspace, key],
        )?)
    }
    pub fn recreate(&self, key: &str, name: &str, color: &str) -> Result<()> {
        self.tx.execute(
            "INSERT INTO folders(workspace_id,name,color,identity) VALUES(?,?,?,?)",
            bind![self.workspace, name, color, key],
        )?;
        self.tx.execute(
            "UPDATE trash SET folder=? WHERE workspace_id=? AND identity=?",
            bind![name, self.workspace, key],
        )?;
        Ok(())
    }
    pub fn trashed_document(&self, id: i64) -> Result<(Kind, i64)> {
        let (drawing,id):(bool,i64)=self.tx.one("SELECT 0,id FROM notes WHERE workspace_id=?1 AND trash_id=?2 UNION ALL SELECT 1,id FROM drawings WHERE workspace_id=?1 AND trash_id=?2",bind![self.workspace,id])?;
        Ok((if drawing { Kind::Drawing } else { Kind::Note }, id))
    }
    pub fn restore(&self, id: i64, folder: &str) -> Result<()> {
        for sql in [
            "UPDATE notes SET folder=?,trash_id=NULL WHERE workspace_id=? AND trash_id=?",
            "UPDATE drawings SET folder=?,trash_id=NULL WHERE workspace_id=? AND trash_id=?",
        ] {
            self.tx.execute(sql, bind![folder, self.workspace, id])?;
        }
        self.purge(id)
    }
    pub fn purge(&self, id: i64) -> Result<()> {
        ensure!(
            self.tx.exists(
                "DELETE FROM trash WHERE workspace_id=? AND id=? AND deleted_at>unixepoch()-? RETURNING id",
                bind![self.workspace, id, RETENTION]
            )?,
            "unknown trash entry"
        );
        Ok(())
    }
}

pub(super) fn expire_batch(db: &mut Session) -> Result<usize> {
    let tx = db.write()?;
    let count=tx.all::<i64>("DELETE FROM trash WHERE (workspace_id,id) IN (SELECT workspace_id,id FROM trash WHERE deleted_at<=unixepoch()-? ORDER BY deleted_at LIMIT 100) RETURNING id",bind![RETENTION])?.len();
    tx.commit()?;
    Ok(count)
}
