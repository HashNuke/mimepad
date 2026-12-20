use super::Kind;
use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};

#[laravel::model::model(table = "notes")]
pub(super) struct Note {
    pub workspace_id: i64,
    pub auto_title: bool,
    pub trash_id: Option<i64>,
    pub id: i64,
    pub folder: String,
    pub title: String,
    pub content: String,
    #[default]
    pub revision: i64,
    #[default]
    #[column("created_at")]
    pub created_ms: i64,
    #[default]
    #[column("updated_at")]
    pub updated_ms: i64,
}

#[laravel::model::model(table = "drawings")]
struct Drawing {
    pub id: i64,
    pub title: String,
    pub folder: String,
    pub revision: i64,
    pub scene: String,
}
pub(super) struct Store<'a> {
    pub tx: &'a Session,
    pub actor: i64,
    pub workspace: i64,
}

impl Store<'_> {
    pub fn folders(&self) -> Result<Vec<Value>> {
        Ok(self
            .tx
            .all::<(String, String, String)>(
                "SELECT name,color,identity FROM folders WHERE workspace_id=? ORDER BY name",
                bind![self.workspace],
            )?
            .into_iter()
            .map(|(name, color, identity)| json!({"name":name,"color":color,"identity":identity}))
            .collect())
    }
    pub fn documents(&self, page: &super::Page) -> Result<Vec<Value>> {
        if page.collection == "Trash" {
            return Ok(Vec::new());
        }
        let mut results = Summaries::new(page);
        let (limit, offset) = results.bounds();
        self.tx.each("WITH docs AS (
            SELECT 'note' kind,id,folder,title,content body,updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE note_id=notes.id AND user_id=?2) starred,auto_title
              FROM notes WHERE workspace_id=?1 AND trash_id IS NULL
            UNION ALL
            SELECT 'drawing',id,folder,title,'',updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE drawing_id=drawings.id AND user_id=?2),0
              FROM drawings WHERE workspace_id=?1 AND trash_id IS NULL)
            SELECT kind,id,folder,title,CASE WHEN ?3 AND instr(body,char(0))=0 THEN substr(body,1,200) ELSE body END,
                updated_at,starred,auto_title FROM docs
            WHERE (CASE WHEN NOT ?3 THEN 1 WHEN ?4 IS NOT NULL THEN folder=?4
                WHEN ?5='Favorites' THEN starred
                WHEN ?5='Notes' THEN kind='note'
                WHEN ?5='Drawings' THEN kind='drawing'
                ELSE 1 END)
            ORDER BY CASE WHEN NOT ?6 THEN updated_at END DESC,id DESC,kind LIMIT ?7 OFFSET ?8",
            bind![self.workspace,self.actor,results.term.is_empty(),page.folder,page.collection,page.title,limit,offset],
            |(kind,id,folder,title,body,updated,starred,auto_title):(String,i64,String,String,String,i64,bool,bool)|{
                results.push(&title,&body,false,|snippet|json!({
                    "kind":kind,"id":id,"folder":folder,"title":title,"snippet":snippet,
                    "updated":updated,"starred":starred,"autoTitle":auto_title
                }));
            })?;
        Ok(results.finish())
    }
    pub fn insert_folder(&self, name: &str) -> Result<bool> {
        Ok(self.tx.exists("INSERT INTO folders(workspace_id,name) VALUES(?,?) ON CONFLICT(workspace_id,name) DO NOTHING RETURNING 1",bind![self.workspace,name])?)
    }
    pub fn folder_names(&self, prefix: &str) -> Result<Vec<String>> {
        Ok(self.tx.all("SELECT name FROM visible_folders WHERE workspace_id=?2 AND instr(name,?1)=1 ORDER BY name",bind![prefix,self.workspace])?)
    }
    pub fn note(&self, id: i64) -> Result<Note> {
        self.tx
            .orm(async {
                Note::query()
                    .filter(
                        Note::workspace_id.eq(self.workspace)
                            & Note::id.eq(id)
                            & Note::trash_id.is_null()
                            & Note::folder.is_in(self.visible_folders()),
                    )
                    .first()
                    .await
            })?
            .ok_or_else(|| anyhow::anyhow!("note does not exist"))
    }
    pub fn rename_folder(&self, old: &str, new: &str) -> Result<()> {
        ensure!(
            self.tx.exists(
                "UPDATE folders SET name=? WHERE workspace_id=? AND name=? RETURNING 1",
                bind![new, self.workspace, old]
            )?,
            "unknown folder"
        );
        Ok(())
    }
    pub fn color(&self, name: &str, color: &str) -> Result<()> {
        ensure!(
            self.tx.exists(
                "UPDATE folders SET color=? WHERE workspace_id=? AND name=? RETURNING 1",
                bind![color, self.workspace, name]
            )?,
            "unknown folder"
        );
        Ok(())
    }
    pub fn zone(&self, zone: &str) -> Result<()> {
        self.tx.execute(
            "UPDATE users SET time_zone=? WHERE id=?",
            bind![zone, self.actor],
        )?;
        Ok(())
    }
    pub fn insert_note(
        &self,
        folder: &str,
        title: &str,
        auto: bool,
        content: &str,
    ) -> Result<(i64, i64)> {
        let note = self.tx.orm(async {
            Note::create()
                .workspace_id(self.workspace)
                .folder(folder)
                .title(title)
                .auto_title(auto)
                .content(content)
                .await
        })?;
        Ok((note.id, note.revision))
    }
    fn visible_folders(&self) -> laravel::db::Builder {
        use laravel::db::{col, table};
        table("visible_folders")
            .select(["name"])
            .filter(col("workspace_id").eq(self.workspace))
    }
    pub fn insert_drawing(&self, folder: &str, title: &str) -> Result<i64> {
        Ok(self.tx.one(r#"INSERT INTO drawings(workspace_id,folder,title,scene) VALUES(?,?,?,'{"elements":[]}') RETURNING id"#,bind![self.workspace,folder,title])?)
    }
    pub fn patch_source(&self, id: i64) -> Result<(String, i64)> {
        self.tx.optional("SELECT content,revision FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",bind![id,self.workspace])?
            .ok_or_else(|| anyhow::anyhow!("note does not exist"))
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
                "UPDATE notes SET content=?1,title=CASE WHEN auto_title THEN ?5 ELSE title END,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND content<>?1 AND trash_id IS NULL RETURNING revision"
            }
            Kind::Drawing => {
                "UPDATE drawings SET scene=?1,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND scene<>?1 AND trash_id IS NULL RETURNING revision"
            }
        };
        let params = bind![content, self.workspace, id, revision, title];
        if let Some(new) = self.tx.optional(
            sql,
            params
                .into_iter()
                .take(if matches!(kind, Kind::Note) { 5 } else { 4 }),
        )? {
            return Ok(Some(new));
        }
        let identical = match kind {
            Kind::Note => {
                "SELECT EXISTS(SELECT 1 FROM notes WHERE workspace_id=? AND id=? AND revision=? AND content=? AND trash_id IS NULL)"
            }
            Kind::Drawing => {
                "SELECT EXISTS(SELECT 1 FROM drawings WHERE workspace_id=? AND id=? AND revision=? AND scene=? AND trash_id IS NULL)"
            }
        };
        if self
            .tx
            .one::<bool>(identical, bind![self.workspace, id, revision, content])?
        {
            return Ok(Some(revision));
        }
        Ok(None)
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
        self.tx
            .execute(sql, bind![self.workspace, self.actor, id])?;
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
            self.tx.execute(sql, bind![title, self.workspace, id])? == 1,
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
            self.tx.execute(sql, bind![folder, self.workspace, id])? == 1,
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
        let new = self.tx.one::<i64>(sql, bind![title, self.workspace, id])?;
        let refs = match kind {
            Kind::Note => {
                "INSERT INTO note_attachments SELECT workspace_id,?,attachment_id FROM note_attachments WHERE workspace_id=? AND note_id=?"
            }
            Kind::Drawing => {
                "INSERT INTO drawing_attachments SELECT workspace_id,?,file_id,attachment_id FROM drawing_attachments WHERE workspace_id=? AND drawing_id=?"
            }
        };
        self.tx.execute(refs, bind![new, self.workspace, id])?;
        Ok(new)
    }
}

impl Store<'_> {
    pub fn board(&self, id: i64) -> Result<(String, String, i64, Value)> {
        let Drawing{folder,title,revision:rev,scene:source,..}=self.tx.one("SELECT id,folder,title,revision,scene FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",bind![self.workspace,id])?;
        Ok((folder, title, rev, serde_json::from_str(&source)?))
    }
    pub fn board_titles(&self) -> Result<Vec<(i64, String, String)>> {
        Ok(self.tx.all("SELECT id,folder,title FROM drawings WHERE workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders) ORDER BY updated_at DESC,id DESC",bind![self.workspace])?)
    }
}

impl Store<'_> {
    pub fn slugs(
        &self,
        requested: &std::collections::HashSet<&str>,
    ) -> Result<std::collections::HashSet<String>> {
        Ok(self
            .tx
            .all(
                "WITH requested AS (SELECT value FROM json_each(?2))
            SELECT slug FROM workspaces WHERE id=?1 AND slug IN requested
            UNION ALL SELECT slug FROM retired_slugs WHERE workspace_id=?1 AND slug IN requested",
                bind![self.workspace, serde_json::to_string(requested)?],
            )?
            .into_iter()
            .collect())
    }

    pub fn linked_notes(
        &self,
        ids: &std::collections::HashSet<i64>,
        previews: bool,
    ) -> Result<std::collections::HashMap<i64, (String, String)>> {
        let rows=self.tx.all::<(i64,String,String)>(
            "SELECT id, CASE WHEN ?3 THEN title ELSE '' END, CASE WHEN ?3 THEN substr(content,1,200) ELSE '' END
             FROM notes WHERE workspace_id=?1 AND trash_id IS NULL AND id IN (SELECT value FROM json_each(?2))
             AND folder IN (SELECT name FROM visible_folders WHERE workspace_id=?1)",
             bind![self.workspace,serde_json::to_string(ids)?,previews])?;
        Ok(rows
            .into_iter()
            .map(|(id, title, text)| (id, (title, text)))
            .collect())
    }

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
        let (
            kind,
            title,
            content,
            created,
            updated,
            revision,
            auto_title,
            starred,
            folder,
            trash_id,
        ): (
            String,
            String,
            String,
            i64,
            i64,
            i64,
            bool,
            bool,
            String,
            Option<i64>,
        ) = self.tx.one(
            sql,
            bind![id, self.workspace, self.actor, trash, super::RETENTION],
        )?;
        Ok(
            json!({"kind":kind,"id":id,"title":title,"content":content,"created":created,"updated":updated,"revision":revision,"autoTitle":auto_title,"starred":starred,"folder":folder,"trashId":trash_id}),
        )
    }
}

// SQLite's built-in lower() only folds ASCII. Preserve Unicode search and
// title order in Rust, streaming rows and retaining only short previews.
pub(super) struct Summaries<'a> {
    page: &'a super::Page,
    pub term: String,
    matched: usize,
    items: std::collections::BTreeMap<(bool, String, usize), Value>,
}
impl<'a> Summaries<'a> {
    pub fn new(page: &'a super::Page) -> Self {
        Self {
            page,
            term: page.query.trim().to_lowercase(),
            matched: 0,
            items: Default::default(),
        }
    }
    pub fn bounds(&self) -> (i64, u32) {
        if self.term.is_empty() && !self.page.title {
            (51, self.page.offset)
        } else {
            (-1, 0)
        }
    }
    pub fn push(
        &mut self,
        title: &str,
        body: &str,
        focused: bool,
        render: impl FnOnce(String) -> Value,
    ) {
        if !self.page.title && self.items.len() >= 51 {
            return;
        }
        let folded = if self.page.title || !self.term.is_empty() {
            title.to_lowercase()
        } else {
            String::new()
        };
        let mut start = 0;
        if !self.term.is_empty() {
            match body.to_lowercase().find(&self.term) {
                None if !folded.contains(&self.term) => return,
                Some(pos) => {
                    let mut bytes = 0;
                    start = body
                        .chars()
                        .take_while(|c| {
                            bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                            bytes <= pos
                        })
                        .count()
                        .saturating_sub(24);
                }
                _ => {}
            }
        }
        let order = self.matched;
        self.matched += 1;
        let offset = self.page.offset as usize;
        let key = if self.page.title {
            let key = (!focused, folded, order);
            // Keep at most one page plus the skipped prefix. SQL supplies the
            // original tie order, including descending IDs and note/drawing ties.
            if self.items.len() >= offset + 51 {
                if self
                    .items
                    .last_key_value()
                    .is_some_and(|(last, _)| last <= &key)
                {
                    return;
                }
                self.items.pop_last();
            }
            key
        } else {
            if !self.term.is_empty() && order < offset {
                return;
            }
            (false, String::new(), order)
        };
        let snippet = body.chars().skip(start).take(200).collect();
        self.items.insert(key, render(snippet));
    }
    pub fn finish(self) -> Vec<Value> {
        let skip = if self.page.title {
            self.page.offset as usize
        } else {
            0
        };
        self.items.into_values().skip(skip).collect()
    }
}
