use super::{
    Kind, RETENTION,
    repository::{Drawing, Folder, Note, Store},
};
use laravel::db::{self, Values, col, table};

#[laravel::model::model(table = "trash")]
struct Trash {
    pub id: i64,
    pub workspace_id: i64,
    pub folder: String,
    pub color: String,
    pub identity: String,
    pub deleted_at: i64,
}
impl Trash {
    fn recoverable(workspace: i64) -> db::Builder<Self> {
        Self::query()
            .filter(Self::workspace_id.eq(workspace))
            .filter(db::raw!("deleted_at > unixepoch() - {RETENTION}"))
    }
}

use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};

impl Store<'_> {
    pub fn has_folder(&self, folder: &str) -> Result<bool> {
        Ok(self.tx.orm(async {
            Folder::scoped(self.workspace)
                .filter(Folder::name.eq(folder))
                .exists()
                .await
        })?)
    }
    pub fn document_folder(&self, kind: Kind, id: i64) -> Result<String> {
        Ok(self
            .tx
            .orm(async {
                match kind {
                    Kind::Note => {
                        Note::active(self.workspace)
                            .filter(Note::id.eq(id))
                            .value(Note::folder)
                            .await
                    }
                    Kind::Drawing => {
                        Drawing::active(self.workspace)
                            .filter(Drawing::id.eq(id))
                            .value(Drawing::folder)
                            .await
                    }
                }
            })?
            .ok_or(crate::storage::Error::Missing)?)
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
            let changed = self.tx.orm(async {
                let values = Values::new()
                    .set("folder", Option::<String>::None)
                    .set("trash_id", entry)
                    .set("revision", col("revision") + 1);
                match kind {
                    Kind::Note => {
                        Note::active(self.workspace)
                            .filter(Note::id.eq(id) & Note::folder.eq(folder))
                            .update_values(values)
                            .await
                    }
                    Kind::Drawing => {
                        Drawing::active(self.workspace)
                            .filter(Drawing::id.eq(id) & Drawing::folder.eq(folder))
                            .update_values(values)
                            .await
                    }
                }
            })?;
            ensure!(changed == 1);
        }
        if target.is_none() {
            ensure!(
                self.tx.orm(async {
                    Folder::scoped(self.workspace)
                        .filter(Folder::name.eq(folder))
                        .delete()
                        .await
                })? > 0
            );
        }
        Ok(())
    }
    pub fn trash_count(&self) -> Result<i64> {
        Ok(self
            .tx
            .orm(async { Trash::recoverable(self.workspace).count().await })?
            .try_into()?)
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
        let row = self
            .tx
            .orm(async {
                Trash::recoverable(self.workspace)
                    .filter(Trash::id.eq(id))
                    .first()
                    .await
            })?
            .ok_or(crate::storage::Error::Missing)?;
        Ok((row.folder, row.color, row.identity))
    }
    pub fn folder_by_id(&self, key: &str) -> Result<Option<String>> {
        Ok(self.tx.orm(async {
            Folder::scoped(self.workspace)
                .filter(Folder::identity.eq(key))
                .value(Folder::name)
                .await
        })?)
    }
    pub fn recreate(&self, key: &str, name: &str, color: &str) -> Result<()> {
        self.tx.orm(async {
            table("folders")
                .insert(
                    Values::new()
                        .set("workspace_id", self.workspace)
                        .set("name", name)
                        .set("color", color)
                        .set("identity", key),
                )
                .await?;
            Trash::query()
                .filter(Trash::workspace_id.eq(self.workspace) & Trash::identity.eq(key))
                .update()
                .folder(name)
                .await
        })?;
        Ok(())
    }
    pub fn trashed_document(&self, id: i64) -> Result<(Kind, i64)> {
        let (drawing,id):(bool,i64)=self.tx.one("SELECT 0,id FROM notes WHERE workspace_id=?1 AND trash_id=?2 UNION ALL SELECT 1,id FROM drawings WHERE workspace_id=?1 AND trash_id=?2",bind![self.workspace,id])?;
        Ok((if drawing { Kind::Drawing } else { Kind::Note }, id))
    }
    pub fn restore(&self, id: i64, folder: &str) -> Result<()> {
        self.tx.orm(async {
            let values = Values::new()
                .set("folder", folder)
                .set("trash_id", Option::<i64>::None);
            Note::query()
                .filter(Note::workspace_id.eq(self.workspace) & Note::trash_id.eq(id))
                .update_values(values.clone())
                .await?;
            Drawing::query()
                .filter(Drawing::workspace_id.eq(self.workspace) & Drawing::trash_id.eq(id))
                .update_values(values)
                .await
        })?;
        self.purge(id)
    }
    pub fn purge(&self, id: i64) -> Result<()> {
        ensure!(
            self.tx.orm(async {
                Trash::recoverable(self.workspace)
                    .filter(Trash::id.eq(id))
                    .delete()
                    .await
            })? > 0,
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

#[cfg(test)]
#[tokio::test]
async fn recoverable_model_scopes_by_workspace_and_expiry() -> Result<()> {
    let (_dir, repo) = super::tests::fixture().await?;
    let db = repo.connect()?;
    db.batch(
        "INSERT INTO trash(workspace_id,folder,color,is_folder,deleted_at,identity)
    VALUES(1,'recent','slate',0,unixepoch(),'first'),(1,'expired','slate',0,0,'second')",
    )?;
    let recent = db.orm(async { Trash::recoverable(1).get().await })?;
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].folder, "recent");
    assert!(!db.orm(async { Trash::recoverable(2).exists().await })?);
    Ok(())
}
