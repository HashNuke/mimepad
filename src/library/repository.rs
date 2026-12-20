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
        let mut q = self.tx.prepare(
            "SELECT name,color,identity FROM folders WHERE workspace_id=? ORDER BY name",
        )?;
        Ok(q.query_map([self.workspace], |r| {
            Ok(json!({"name":r.get::<_,String>(0)?,"color":r.get::<_,String>(1)?,"identity":r.get::<_,String>(2)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn documents(&self, page: &super::Page) -> Result<Vec<Value>> {
        self.tx.create_scalar_function(
            "mp_lower",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
                | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
        )?;
        self.tx.create_scalar_function(
            "mp_snippet",
            2,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
                | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            |ctx| {
                let body = ctx.get_raw(0).as_str()?;
                let term = ctx.get_raw(1).as_str()?;
                let start = if term.is_empty() {
                    0
                } else {
                    let folded = body.to_lowercase();
                    let pos = folded.find(term).unwrap_or_default();
                    let mut bytes = 0;
                    body.chars()
                        .take_while(|c| {
                            bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                            bytes <= pos
                        })
                        .count()
                        .saturating_sub(24)
                };
                Ok(body.chars().skip(start).take(200).collect::<String>())
            },
        )?;
        if page.collection == "Trash" {
            return Ok(vec![]);
        }
        let mut q=self.tx.prepare("WITH docs AS (
            SELECT 'note' kind,id,folder,title,content body,updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE note_id=notes.id AND user_id=?2) starred,auto_title
              FROM notes WHERE workspace_id=?1 AND trash_id IS NULL
            UNION ALL
            SELECT 'drawing',id,folder,title,'',updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE drawing_id=drawings.id AND user_id=?2),0
              FROM drawings WHERE workspace_id=?1 AND trash_id IS NULL)
            SELECT kind,id,folder,title,mp_snippet(body,?3),
                updated_at,starred,auto_title FROM docs
            WHERE (CASE WHEN ?3<>'' THEN instr(mp_lower(title),?3)>0 OR instr(mp_lower(body),?3)>0
                WHEN ?4 IS NOT NULL THEN folder=?4
                WHEN ?5='Favorites' THEN starred
                WHEN ?5='Notes' THEN kind='note'
                WHEN ?5='Drawings' THEN kind='drawing'
                ELSE 1 END)
            ORDER BY CASE WHEN ?6 THEN mp_lower(title) END, CASE WHEN NOT ?6 THEN updated_at END DESC,id DESC,kind LIMIT 51 OFFSET ?7")?;
        Ok(q.query_map(params![self.workspace,self.actor,page.query.trim().to_lowercase(),page.folder,page.collection,page.title,page.offset],|r|Ok(json!({
 "kind":r.get::<_,String>(0)?,"id":r.get::<_,i64>(1)?,"folder":r.get::<_,String>(2)?,
 "title":r.get::<_,String>(3)?,"snippet":r.get::<_,String>(4)?,
 "updated":r.get::<_,i64>(5)?,"starred":r.get::<_,bool>(6)?,"autoTitle":r.get::<_,bool>(7)?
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
        self.document_folder(kind, id)?;
        let sql = match (kind, starred) {
            (Kind::Note, true) => {
                "INSERT INTO favorites(workspace_id,user_id,note_id) VALUES(?,?,?) ON CONFLICT DO NOTHING"
            }
            (Kind::Drawing, true) => {
                "INSERT INTO favorites(workspace_id,user_id,drawing_id) VALUES(?,?,?) ON CONFLICT DO NOTHING"
            }
            (Kind::Note, false) => {
                "DELETE FROM favorites WHERE workspace_id=? AND user_id=? AND note_id=?"
            }
            (Kind::Drawing, false) => {
                "DELETE FROM favorites WHERE workspace_id=? AND user_id=? AND drawing_id=?"
            }
        };
        self.tx.execute(sql, [self.workspace, self.actor, id])?;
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
        let (folder,title,rev,source)=self.tx.query_row("SELECT folder,title,revision,scene FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",[self.workspace,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get::<_,String>(3)?)))?;
        Ok((folder, title, rev, serde_json::from_str(&source)?))
    }
    pub fn board_titles(&self) -> Result<Vec<(i64, String, String)>> {
        let mut q=self.tx.prepare("SELECT id,folder,title FROM drawings WHERE workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders) ORDER BY updated_at DESC,id DESC")?;
        Ok(
            q.query_map([self.workspace], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?,
        )
    }
}

impl Store<'_> {
    pub fn card_preview(&self, id: i64) -> Result<Option<(String, String)>> {
        Ok(self.tx.query_row(
            "SELECT title, substr(content,1,200) FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",
            [self.workspace,id],|row|Ok((row.get(0)?,row.get(1)?)),
        ).optional()?)
    }

    pub fn active_note(&self, id: i64) -> Result<bool> {
        Ok(self.tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders))",
            [self.workspace, id],
            |r| r.get(0),
        )?)
    }
}

impl Store<'_> {
    pub fn document(&self, kind: Kind, id: i64, trash: bool) -> Result<Value> {
        let sql=match kind {
            Kind::Note=>"SELECT 'note',n.title,n.content,n.created_at,n.updated_at,n.revision,n.auto_title,
              EXISTS(SELECT 1 FROM favorites WHERE note_id=n.id AND user_id=?3),coalesce(n.folder,t.folder),n.trash_id
              FROM notes n LEFT JOIN trash t ON t.id=n.trash_id AND t.workspace_id=n.workspace_id
              WHERE n.id=?1 AND n.workspace_id=?2 AND (n.trash_id IS NULL OR (?4 AND t.deleted_at>unixepoch()-?5))",
            Kind::Drawing=>"SELECT 'drawing',n.title,n.scene,n.created_at,n.updated_at,n.revision,0,
              EXISTS(SELECT 1 FROM favorites WHERE drawing_id=n.id AND user_id=?3),coalesce(n.folder,t.folder),n.trash_id
              FROM drawings n LEFT JOIN trash t ON t.id=n.trash_id AND t.workspace_id=n.workspace_id
              WHERE n.id=?1 AND n.workspace_id=?2 AND (n.trash_id IS NULL OR (?4 AND t.deleted_at>unixepoch()-?5))"
        };
        Ok(self.tx.query_row(sql,params![id,self.workspace,self.actor,trash,super::RETENTION],|r|Ok(json!({
            "kind":r.get::<_,String>(0)?,"id":id,"title":r.get::<_,String>(1)?,"content":r.get::<_,String>(2)?,
            "created":r.get::<_,i64>(3)?,"updated":r.get::<_,i64>(4)?,"revision":r.get::<_,i64>(5)?,
            "autoTitle":r.get::<_,bool>(6)?,"starred":r.get::<_,bool>(7)?,"folder":r.get::<_,String>(8)?,"trashId":r.get::<_,Option<i64>>(9)?
        })))?)
    }
}

impl Store<'_> {
    pub fn recognizes_slug(&self, slug: &str) -> Result<bool> {
        Ok(self.tx.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1 AND slug=?2 UNION ALL SELECT 1 FROM retired_slugs WHERE workspace_id=?1 AND slug=?2)",params![self.workspace,slug],|r|r.get(0))?)
    }
}
