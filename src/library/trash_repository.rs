use super::{
    Kind, RETENTION,
    repository::{Drawing, Folder, Note, Store},
};
use laravel::db::{self, Values, col};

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
    // Allocate one trash entry per document in a transaction-local mapping.
    // The writer is reserved before allocating IDs, including on an empty table.
    pub fn discard_branch(&self, folder: &str) -> Result<()> {
        self.tx.batch("CREATE TEMP TABLE branch(name TEXT PRIMARY KEY,identity TEXT UNIQUE,label TEXT,parent TEXT,color TEXT) WITHOUT ROWID;
            CREATE TEMP TABLE removed_docs(drawing INTEGER,doc INTEGER,entry INTEGER,folder TEXT,PRIMARY KEY(drawing,doc)) WITHOUT ROWID;")?;
        ensure!(self.tx.execute("WITH RECURSIVE tree AS (
           SELECT * FROM folders WHERE workspace_id=?1 AND name=?2
           UNION ALL SELECT f.* FROM tree t CROSS JOIN folders f ON f.workspace_id=?1 AND f.parent=t.identity)
           INSERT INTO branch SELECT name,identity,coalesce(label,name),parent,color FROM tree",bind![self.workspace,folder])?>0,"unknown folder");
        self.tx.execute("INSERT INTO removed_docs
           SELECT drawing,id,coalesce((SELECT seq FROM sqlite_sequence WHERE name='trash'),0)+row_number() OVER (),folder
           FROM (SELECT 0 drawing,id,folder FROM notes WHERE workspace_id=?1 AND folder IN (SELECT name FROM branch)
             UNION ALL SELECT 1,id,folder FROM drawings WHERE workspace_id=?1 AND folder IN (SELECT name FROM branch))",bind![self.workspace])?;
        self.tx.execute("INSERT INTO trash(id,workspace_id,folder,color,is_folder,deleted_at,identity)
           SELECT entry,?1,b.label,b.color,0,unixepoch(),b.identity FROM removed_docs d JOIN branch b ON b.name=d.folder",bind![self.workspace])?;
        for sql in [
            "UPDATE notes SET folder=NULL,trash_id=r.entry,revision=revision+1 FROM removed_docs r WHERE r.drawing=0 AND notes.workspace_id=?1 AND notes.id=r.doc",
            "UPDATE drawings SET folder=NULL,trash_id=r.entry,revision=revision+1 FROM removed_docs r WHERE r.drawing=1 AND drawings.workspace_id=?1 AND drawings.id=r.doc",
            "WITH RECURSIVE needed(identity) AS (
                SELECT b.identity FROM branch b WHERE EXISTS(SELECT 1 FROM trash t WHERE t.workspace_id=?1 AND t.identity=b.identity)
                  OR EXISTS(SELECT 1 FROM removed_folders r WHERE r.workspace_id=?1 AND r.parent=b.identity)
                UNION SELECT b.parent FROM branch b JOIN needed n USING(identity) WHERE b.parent IS NOT NULL)
             INSERT INTO removed_folders SELECT ?1,identity,parent,label,color FROM branch JOIN needed USING(identity)",
            "UPDATE folders SET parent=NULL,label=NULL WHERE workspace_id=?1 AND name IN (SELECT name FROM branch)",
            "DELETE FROM folders WHERE workspace_id=?1 AND name IN (SELECT name FROM branch)",
        ] {
            self.tx.execute(sql, bind![self.workspace])?;
        }
        Ok(())
    }

    pub fn discard(&self, folder: &str, kind: Kind, id: i64) -> Result<()> {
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
        // The FTS triggers also contribute to the driver’s affected-row count.
        ensure!(changed > 0);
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
            CASE WHEN ?3 AND instr(n.content,char(0))=0 THEN substr(n.content,1,200) ELSE coalesce(n.content,'') END,t.deleted_at,
            (WITH RECURSIVE lineage(identity,label,parent,depth) AS (
              SELECT identity,label,parent,0 FROM recovery_folders WHERE workspace_id=t.workspace_id AND identity=t.identity
              UNION ALL SELECT f.identity,f.label,f.parent,l.depth+1 FROM lineage l JOIN recovery_folders f
                ON f.workspace_id=t.workspace_id AND f.identity=l.parent)
             SELECT json_group_array(json_array(l.label,
               (WITH RECURSIVE choices(label,n) AS (
                 SELECT l.label,1 UNION ALL SELECT l.label||' ('||(n+1)||')',n+1 FROM choices
                 WHERE EXISTS(SELECT 1 FROM folders f WHERE f.workspace_id=t.workspace_id AND f.identity<>l.identity
                    AND f.parent=l.parent AND f.label=choices.label)
                    OR (l.parent IS NULL AND EXISTS(SELECT 1 FROM folders f WHERE f.workspace_id=t.workspace_id
                       AND f.identity<>l.identity AND f.name=choices.label)))
                SELECT label FROM choices ORDER BY n DESC LIMIT 1)) ORDER BY depth DESC) FROM lineage l)
            FROM trash t LEFT JOIN notes n ON n.workspace_id=t.workspace_id AND n.trash_id=t.id
            LEFT JOIN drawings d ON d.workspace_id=t.workspace_id AND d.trash_id=t.id
            WHERE t.workspace_id=?2 AND t.deleted_at>unixepoch()-?1
            ORDER BY (t.id=?6) DESC, CASE WHEN NOT ?4 THEN t.deleted_at END DESC,t.id DESC LIMIT ?7 OFFSET ?5",
            bind![RETENTION,self.workspace,results.term.is_empty(),page.title,offset,page.focus,limit],
            |(id,folder,color,identity,days,kind,doc,title,body,deleted,path):(i64,String,String,String,i64,String,i64,String,String,i64,String)|{
                let (mut path,destination):(Vec<_>,Vec<_>)=serde_json::from_str::<Vec<(String,String)>>(&path).unwrap_or_default().into_iter().unzip();
                if path.is_empty(){path.push(folder.clone());}
                results.push(&title,&body,page.focus==Some(id),|snippet|json!({
                    "id":id,"folder":folder,"path":path,"destination":destination,"color":color,"originalFolderId":identity,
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
    pub fn restore_folder(&self, key: &str, original: &str, color: &str) -> Result<String> {
        if let Some(name) = self.folder_by_id(key)? {
            return Ok(name);
        }
        let mut chain = self.tx.all::<(String,Option<String>,String,String)>(
           "WITH RECURSIVE chain(identity,parent,label,color,level) AS (
             SELECT identity,parent,label,color,0 FROM removed_folders WHERE workspace_id=?1 AND identity=?2
             UNION ALL SELECT r.identity,r.parent,r.label,r.color,c.level+1 FROM chain c JOIN removed_folders r
               ON r.workspace_id=?1 AND r.identity=c.parent)
            SELECT identity,parent,label,color FROM chain ORDER BY level DESC",bind![self.workspace,key])?;
        // Entries created by earlier binaries have only the flat snapshot.
        if chain.is_empty() {
            chain.push((key.to_owned(), None, original.to_owned(), color.to_owned()));
        }
        let mut folder = String::new();
        for (identity, parent, label, color) in chain {
            folder=self.tx.one("WITH RECURSIVE choices(label,n) AS (
                SELECT ?3,1 UNION ALL SELECT ?3||' ('||(n+1)||')',n+1 FROM choices
                WHERE EXISTS(SELECT 1 FROM folders f WHERE f.workspace_id=?1 AND f.parent=?2 AND f.label=choices.label)
                OR (?2 IS NULL AND EXISTS(SELECT 1 FROM folders f WHERE f.workspace_id=?1 AND f.name=choices.label)))
              INSERT INTO folders(workspace_id,name,identity,parent,label,color)
              SELECT ?1,CASE WHEN ?2 IS NULL THEN label ELSE 'folder-'||lower(hex(randomblob(16))) END,
                 ?4,?2,CASE WHEN ?2 IS NOT NULL THEN label END,?5 FROM choices ORDER BY n DESC LIMIT 1 RETURNING name",
              bind![self.workspace,parent,label,identity,color])?;
        }
        Ok(folder)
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
