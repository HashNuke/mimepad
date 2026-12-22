use super::Write;
use crate::{
    library::{Conflict, policy::Denied},
    storage::{Session, bind},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

pub struct Store<'a> {
    pub tx: &'a Session,
    pub ws: i64,
    pub address: String,
}
impl Store<'_> {
    pub fn personal(&self, actor: i64) -> Result<bool> {
        Ok(self.tx.exists(
            "SELECT 1 FROM workspaces WHERE id=? AND personal_owner=?",
            bind![self.ws, actor],
        )?)
    }
    pub fn folders(&self) -> Result<Value> {
        let rows=self.tx.all::<(i64,String,String,String,String,i64)>("SELECT number,folder,salt,wrapped,name,version FROM secret_folders WHERE workspace=? ORDER BY number",bind![self.ws])?;
        Ok(
            json!({"folders":rows.into_iter().map(|(number,folder,salt,wrapped,name,version)|json!({ "number":number,"folder":folder,"salt":salt,"wrapped":wrapped,"name":name,"version":version})).collect::<Vec<_>>()}),
        )
    }
    pub fn create(&self, folder: &str, salt: &str, wrapped: &str, name: &str) -> Result<Value> {
        let number:i64=self.tx.one("INSERT INTO secret_folders(workspace,folder,salt,wrapped,name) VALUES(?,?,?,?,?) RETURNING number",bind![self.ws,folder,salt,wrapped,name])?;
        Ok(json!({"number":number}))
    }
    pub fn generation(&self, folder: &str) -> Result<i64> {
        Ok(self.tx.one(
            "SELECT generation FROM secret_folders WHERE workspace=? AND folder=?",
            bind![self.ws, folder],
        )?)
    }
    pub fn changed(&self, folder: &str) -> Result<()> {
        ensure!(
            self.tx.execute(
                "UPDATE secret_folders SET generation=generation+1 WHERE workspace=? AND folder=?",
                bind![self.ws, folder]
            )? == 1,
            Denied
        );
        Ok(())
    }
    pub fn url(&self, kind: &str, id: i64) -> String {
        format!("{}/{}s/{}", self.address, kind, id)
    }
    pub fn locate(&self, kind: &str, id: i64) -> Result<Value> {
        let (folder,uid):(String,String)=self.tx.one("SELECT folder,uid FROM secret_documents WHERE workspace=? AND kind=? AND id=? AND deleted IS NULL",bind![self.ws,kind,id])?;
        Ok(json!({"folder":folder,"uid":uid,"id":id,"kind":kind,"url":self.url(kind,id)}))
    }
    pub fn page(&self, folder: &str, before: i64, scan: bool, trash: bool) -> Result<Value> {
        let generation = self.generation(folder)?;
        let limit = if scan { 4 } else { 50 };
        let total = if scan && before == i64::MAX {
            Some(self.tx.one::<i64>("SELECT count(*) FROM secret_documents WHERE workspace=? AND folder=? AND deleted IS NULL",bind![self.ws,folder])?)
        } else {
            None
        };
        macro_rules! page_sql {
            ($filter:literal) => {
                concat!(
                    "SELECT id,uid,kind,title,revision,
      CASE WHEN ?4 AND kind='note' THEN payload ELSE '' END payload,
      coalesce(31-(unixepoch()-deleted)/86400,0) days
      FROM secret_documents WHERE workspace=?1 AND folder=?2 AND id<?3
      AND ",
                    $filter,
                    " ORDER BY id DESC LIMIT ?5"
                )
            };
        }
        let sql = if trash {
            page_sql!("deleted>unixepoch()-2678400")
        } else {
            page_sql!("deleted IS NULL")
        };
        let mut rows = self
            .tx
            .all::<Summary>(sql, bind![self.ws, folder, before, scan, limit + 1])?;
        let cursor = if rows.len() > limit as usize {
            rows.pop();
            rows.last().map(|r| format!("{folder}/{}", r.id))
        } else {
            None
        };
        let docs = rows.into_iter().map(|r| {
      let mut doc = json!({"id":r.id,"uid":r.uid,"kind":r.kind,"title":r.title,"revision":r.revision,"days":r.days,"url":self.url(&r.kind,r.id)});
      if scan && r.kind=="note" { doc["payload"]=Value::String(r.payload); }
      doc
    }).collect::<Vec<_>>();
        Ok(json!({"documents":docs,"cursor":cursor,"generation":generation,"total":total}))
    }
    pub fn read(&self, folder: &str, uid: &str) -> Result<Value> {
        let (id,kind,title,revision,payload):(i64,String,String,i64,String)=self.tx.one("SELECT id,kind,title,revision,payload FROM secret_documents WHERE workspace=? AND folder=? AND uid=? AND deleted IS NULL",bind![self.ws,folder,uid])?;
        let files = self.tx.all::<(String, String)>(
            "SELECT file,payload FROM secret_files WHERE workspace=? AND folder=? AND uid=?",
            bind![self.ws, folder, uid],
        )?;
        Ok(
            json!({"id":id,"kind":kind,"uid":uid,"title":title,"revision":revision,"payload":payload,"url":self.url(&kind,id),"files":files.into_iter().map(|(id,payload)|json!({"id":id,"payload":payload})).collect::<Vec<_>>()}),
        )
    }
    // Reserve one public ID under the same SQLite write lock as ordinary AUTOINCREMENT inserts.
    // No placeholder record enters a searchable table, even temporarily.
    fn reserve(&self, kind: &str) -> Result<i64> {
        let table = if kind == "note" { "notes" } else { "drawings" };
        self.tx.execute("INSERT INTO sqlite_sequence(name,seq) SELECT ?1,0 WHERE NOT EXISTS(SELECT 1 FROM sqlite_sequence WHERE name=?1)",bind![table])?;
        let id:i64=self.tx.one("UPDATE sqlite_sequence SET seq=(SELECT max(seq) FROM sqlite_sequence WHERE name IN ('notes','drawings'))+1 WHERE name=? RETURNING seq",bind![table])?;
        Ok(id)
    }
    fn stale(&self, folder: &str, uid: &str, kind: Option<&str>) -> Result<Value> {
        ensure!(self.tx.exists("SELECT 1 FROM secret_documents WHERE workspace=?1 AND folder=?2 AND uid=?3 AND deleted IS NULL AND (?4='' OR kind=?4)",bind![self.ws,folder,uid,kind.unwrap_or("")])?,Denied);
        Err(Conflict.into())
    }
    pub fn save(&self, w: &Write) -> Result<Value> {
        let id = if w.revision == 0 {
            let id = self.reserve(&w.kind)?;
            let changed=self.tx.execute("INSERT INTO secret_documents(id,workspace,folder,uid,kind,title,payload) VALUES(?,?,?,?,?,?,?) ON CONFLICT(uid) DO NOTHING",bind![id,self.ws,w.folder,w.uid,w.kind,w.title,w.payload])?;
            if changed != 1 {
                return self.stale(&w.folder, &w.uid, Some(&w.kind));
            }
            id
        } else {
            match self.tx.optional::<i64>("UPDATE secret_documents SET title=?,payload=?,revision=revision+1 WHERE workspace=? AND folder=? AND uid=? AND kind=? AND revision=? AND deleted IS NULL RETURNING id",bind![w.title,w.payload,self.ws,w.folder,w.uid,w.kind,w.revision])?{Some(id)=>id,None=>return self.stale(&w.folder,&w.uid,Some(&w.kind))}
        };
        if w.kind == "drawing" {
            let uploads = serde_json::to_string(&w.uploads)?;
            let files = serde_json::to_string(&w.files)?;
            self.tx.execute("INSERT INTO secret_files SELECT ?1,?2,?3,json_extract(value,'$.id'),json_extract(value,'$.payload') FROM json_each(?4)",bind![self.ws,w.folder,w.uid,uploads])?;
            self.tx.execute("DELETE FROM secret_files WHERE workspace=?1 AND folder=?2 AND uid=?3 AND file NOT IN(SELECT value FROM json_each(?4))",bind![self.ws,w.folder,w.uid,files])?;
            let (count,size):(i64,i64)=self.tx.one("SELECT count(*),coalesce(sum(length(payload)),0) FROM secret_files WHERE workspace=? AND folder=? AND uid=?",bind![self.ws,w.folder,w.uid])?;
            ensure!(
                count == w.files.len() as i64 && size <= 24 * 1024 * 1024,
                "invalid file set"
            );
        }
        self.changed(&w.folder)?;
        Ok(json!({"id":id,"revision":w.revision+1,"url":self.url(&w.kind,id)}))
    }
    pub fn trash(&self, folder: &str, uid: &str, revision: i64) -> Result<()> {
        if self.tx.execute("UPDATE secret_documents SET deleted=unixepoch() WHERE workspace=? AND folder=? AND uid=? AND revision=? AND deleted IS NULL",bind![self.ws,folder,uid,revision])?==0 {self.stale(folder,uid,None)?;}
        self.changed(folder)
    }
    pub fn recover(&self, folder: &str, uid: &str, purge: bool) -> Result<()> {
        let sql = if purge {
            "DELETE FROM secret_documents WHERE workspace=? AND folder=? AND uid=? AND deleted>unixepoch()-2678400"
        } else {
            "UPDATE secret_documents SET deleted=NULL WHERE workspace=? AND folder=? AND uid=? AND deleted>unixepoch()-2678400"
        };
        ensure!(
            self.tx.execute(sql, bind![self.ws, folder, uid])? > 0,
            Denied
        );
        self.changed(folder)
    }
    pub fn confirm(&self, session: &str, folder: &str, digest: &str) -> Result<()> {
        self.generation(folder)?;
        self.tx.execute(
            "DELETE FROM secret_confirmations WHERE expires<=unixepoch() OR session=?",
            bind![session],
        )?;
        self.tx.execute(
            "INSERT INTO secret_confirmations VALUES(?,?,?,unixepoch()+120)",
            bind![digest, session, folder],
        )?;
        Ok(())
    }
    pub fn remove(
        &self,
        session: &str,
        folder: &str,
        digest: &str,
        confirmation: &str,
    ) -> Result<()> {
        ensure!(self.tx.optional::<i64>("DELETE FROM secret_folders WHERE workspace=?1 AND folder=?2 AND name=?3 AND EXISTS(SELECT 1 FROM secret_confirmations WHERE folder=?2 AND session=?4 AND digest=?5 AND expires>unixepoch()) RETURNING number",bind![self.ws,folder,confirmation,session,digest])?.is_some(),Denied);
        Ok(())
    }
}
#[derive(laravel::db::FromRow)]
struct Summary {
    id: i64,
    uid: String,
    kind: String,
    title: String,
    revision: i64,
    payload: String,
    days: i64,
}
pub fn expire(db: &Session) -> Result<()> {
    while db.execute("DELETE FROM secret_documents WHERE id IN (SELECT id FROM secret_documents WHERE deleted<=unixepoch()-2678400 LIMIT 100)",[])? >= 100{}
    Ok(())
}
