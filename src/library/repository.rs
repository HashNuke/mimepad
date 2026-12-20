use super::Kind;
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

pub(super) struct Store<'a> {
    pub tx: &'a Connection,
    pub actor: i64,
    pub workspace: i64,
}

impl Store<'_> {
    pub fn folders(&self) -> Result<Vec<Value>> {
        let mut q = self
            .tx
            .prepare("SELECT name,color FROM folders WHERE workspace_id=? ORDER BY name")?;
        Ok(q.query_map([self.workspace], |r| {
            Ok(json!({"name":r.get::<_,String>(0)?,"color":r.get::<_,String>(1)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn documents(&self) -> Result<Vec<Value>> {
        let mut q=self.tx.prepare("SELECT 'note',id,folder,title,content,created_at,updated_at,revision,starred,auto_title FROM notes WHERE workspace_id=?1 AND trash_id IS NULL
 UNION ALL SELECT 'drawing',id,folder,title,scene,created_at,updated_at,revision,starred,0 FROM drawings WHERE workspace_id=?1 AND trash_id IS NULL ORDER BY updated_at DESC,id DESC")?;
        Ok(q.query_map([self.workspace],|r|Ok(json!({
 "kind":r.get::<_,String>(0)?,"id":r.get::<_,i64>(1)?,"folder":r.get::<_,String>(2)?,
 "title":r.get::<_,String>(3)?,"content":r.get::<_,String>(4)?,"created":r.get::<_,i64>(5)?,
 "updated":r.get::<_,i64>(6)?,"revision":r.get::<_,i64>(7)?,"starred":r.get::<_,bool>(8)?,"autoTitle":r.get::<_,bool>(9)?
 })))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn folder(&self, name: &str, reuse: bool) -> Result<()> {
        let count = self.tx.execute(
            "INSERT INTO folders(workspace_id,name) VALUES(?,?) ON CONFLICT(workspace_id,name) DO NOTHING",
            params![self.workspace, name],
        )?;
        ensure!(reuse || count == 1, "folder exists");
        Ok(())
    }
    pub fn rename_folder(&self, old: &str, new: &str) -> Result<()> {
        ensure!(
            self.tx.execute(
                "UPDATE folders SET name=? WHERE workspace_id=? AND name=?",
                params![new, self.workspace, old]
            )? == 1,
            "unknown folder"
        );
        Ok(())
    }
    pub fn color(&self, name: &str, color: &str) -> Result<()> {
        ensure!(
            self.tx.execute(
                "UPDATE folders SET color=? WHERE workspace_id=? AND name=?",
                params![color, self.workspace, name]
            )? == 1,
            "unknown folder"
        );
        Ok(())
    }
    pub fn zone(&self, zone: &str) -> Result<()> {
        self.tx.execute(
            "UPDATE users SET time_zone=? WHERE id=?",
            params![zone, self.actor],
        )?;
        Ok(())
    }
    pub fn create(&self, kind: Kind, folder: &str, title: &str, auto: bool) -> Result<i64> {
        match kind{
 Kind::Note=>self.tx.execute("INSERT INTO notes(workspace_id,folder,title,auto_title,content) VALUES(?,?,?,?,'')",params![self.workspace,folder,title,auto])?,
 Kind::Drawing=>self.tx.execute("INSERT INTO drawings(workspace_id,folder,title,scene) VALUES(?,?,?,'{\"elements\":[]}')",params![self.workspace,folder,title])?,
 };
        Ok(self.tx.last_insert_rowid())
    }
    pub fn save(
        &self,
        kind: Kind,
        id: i64,
        revision: i64,
        content: &str,
        title: &str,
    ) -> Result<Option<i64>> {
        let sql = match kind {
            Kind::Note => {
                "UPDATE notes SET content=?1,title=CASE WHEN auto_title THEN ?5 ELSE title END,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND trash_id IS NULL RETURNING revision"
            }
            Kind::Drawing => {
                "UPDATE drawings SET scene=?1,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND trash_id IS NULL RETURNING revision"
            }
        };
        let identical = match kind {
            Kind::Note => {
                "SELECT EXISTS(SELECT 1 FROM notes WHERE workspace_id=? AND id=? AND revision=? AND content=? AND trash_id IS NULL)"
            }
            Kind::Drawing => {
                "SELECT EXISTS(SELECT 1 FROM drawings WHERE workspace_id=? AND id=? AND revision=? AND scene=? AND trash_id IS NULL)"
            }
        };
        if self.tx.query_row(
            identical,
            params![self.workspace, id, revision, content],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(Some(revision));
        }
        let params = params![content, self.workspace, id, revision, title];
        Ok(self
            .tx
            .query_row(
                sql,
                &params[..if matches!(kind, Kind::Note) { 5 } else { 4 }],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn star(&self, kind: Kind, id: i64, starred: bool) -> Result<()> {
        let sql = match kind {
            Kind::Note => {
                "UPDATE notes SET starred=? WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
            Kind::Drawing => {
                "UPDATE drawings SET starred=? WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
        };
        ensure!(
            self.tx.execute(sql, params![starred, self.workspace, id])? == 1,
            "unknown document"
        );
        Ok(())
    }
    pub fn rename(&self, kind: Kind, id: i64, title: &str) -> Result<()> {
        let sql = match kind {
            Kind::Note => {
                "UPDATE notes SET title=?,auto_title=0 WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
            Kind::Drawing => {
                "UPDATE drawings SET title=? WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
        };
        ensure!(
            self.tx.execute(sql, params![title, self.workspace, id])? == 1,
            "unknown document"
        );
        Ok(())
    }
    pub fn move_to(&self, kind: Kind, id: i64, folder: &str) -> Result<()> {
        let sql = match kind {
            Kind::Note => {
                "UPDATE notes SET folder=? WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
            Kind::Drawing => {
                "UPDATE drawings SET folder=? WHERE workspace_id=? AND id=? AND trash_id IS NULL"
            }
        };
        ensure!(
            self.tx.execute(sql, params![folder, self.workspace, id])? == 1,
            "unknown document"
        );
        Ok(())
    }
    pub fn duplicate(&self, kind: Kind, id: i64, title: &str) -> Result<i64> {
        let sql = match kind {
            Kind::Note => {
                "INSERT INTO notes(workspace_id,folder,title,content) SELECT workspace_id,folder,?,content FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL RETURNING id"
            }
            Kind::Drawing => {
                "INSERT INTO drawings(workspace_id,folder,title,scene) SELECT workspace_id,folder,?,scene FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL RETURNING id"
            }
        };
        let new = self
            .tx
            .query_row(sql, params![title, self.workspace, id], |r| {
                r.get::<_, i64>(0)
            })?;
        let refs = match kind {
            Kind::Note => {
                "INSERT INTO note_attachments SELECT workspace_id,?,attachment_id FROM note_attachments WHERE workspace_id=? AND note_id=?"
            }
            Kind::Drawing => {
                "INSERT INTO drawing_attachments SELECT workspace_id,?,file_id,attachment_id FROM drawing_attachments WHERE workspace_id=? AND drawing_id=?"
            }
        };
        self.tx.execute(refs, params![new, self.workspace, id])?;
        Ok(new)
    }
}

impl Store<'_> {
    pub fn board(&self, id: i64) -> Result<(String, String, i64, Value)> {
        let (folder,title,rev,source)=self.tx.query_row("SELECT folder,title,revision,scene FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL",[self.workspace,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get::<_,String>(3)?)))?;
        Ok((folder, title, rev, serde_json::from_str(&source)?))
    }
    pub fn board_titles(&self) -> Result<Vec<(i64, String, String)>> {
        let mut q=self.tx.prepare("SELECT id,folder,title FROM drawings WHERE workspace_id=? AND trash_id IS NULL ORDER BY updated_at DESC,id DESC")?;
        Ok(
            q.query_map([self.workspace], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?,
        )
    }
}

impl Store<'_> {
    pub fn card_preview(&self, id: i64) -> Result<Option<(String, String)>> {
        Ok(self.tx.query_row(
            "SELECT title, substr(content,1,200) FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL",
            [self.workspace,id],|row|Ok((row.get(0)?,row.get(1)?)),
        ).optional()?)
    }

    pub fn active_note(&self, id: i64) -> Result<bool> {
        Ok(self.tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL)",
            [self.workspace, id],
            |r| r.get(0),
        )?)
    }
}
