use super::Kind;
use laravel::db::{self, Values, col, table};

// Folder identity is unique within a workspace. Always use scoped builders
// rather than instance writes that would filter by the identity alone.
#[laravel::model::model(table = "folders")]
pub(super) struct Folder {
    #[key]
    pub identity: String,
    pub workspace_id: i64,
    pub name: String,
    pub color: String,
}
impl Folder {
    pub(super) fn scoped(workspace: i64) -> db::Builder<Self> {
        Self::query().filter(Self::workspace_id.eq(workspace))
    }
}

fn visible_folders(workspace: i64) -> db::Builder {
    table("visible_folders")
        .select(["name"])
        .filter(col("workspace_id").eq(workspace))
}

use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};

#[laravel::model::model(table = "notes")]
pub(crate) struct Note {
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
pub(super) struct Drawing {
    pub workspace_id: i64,
    pub trash_id: Option<i64>,
    pub id: i64,
    pub title: String,
    pub folder: String,
    #[default]
    pub revision: i64,
    pub scene: String,
}
impl Note {
    pub(super) fn active(workspace: i64) -> db::Builder<Self> {
        Self::query().filter(
            Self::workspace_id.eq(workspace)
                & Self::trash_id.is_null()
                & Self::folder.is_in(visible_folders(workspace)),
        )
    }
}
impl Drawing {
    pub(super) fn active(workspace: i64) -> db::Builder<Self> {
        Self::query().filter(
            Self::workspace_id.eq(workspace)
                & Self::trash_id.is_null()
                & Self::folder.is_in(visible_folders(workspace)),
        )
    }
}
pub(super) struct Store<'a> {
    pub tx: &'a Session,
    pub actor: i64,
    pub workspace: i64,
}

impl Store<'_> {
    pub fn documents(&self, page: &super::Page) -> Result<Vec<Value>> {
        if page.collection == "Trash" {
            return Ok(Vec::new());
        }
        let mut results = Summaries::new(page);
        let (limit, offset) = results.bounds();
        let folder = page
            .folder
            .as_deref()
            .filter(|_| results.term.is_empty() || page.scoped);
        self.tx.each("WITH RECURSIVE subtree(name,identity) AS (
            SELECT name,identity FROM visible_folders WHERE workspace_id=?1 AND name=?4
            UNION ALL SELECT f.name,f.identity FROM subtree s JOIN visible_folders f
            ON f.workspace_id=?1 AND f.parent=s.identity),
          docs AS (
            SELECT 'note' kind,id,folder,title,content body,updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE note_id=notes.id AND user_id=?2) starred,auto_title
              FROM notes WHERE workspace_id=?1 AND trash_id IS NULL
            UNION ALL
            SELECT 'drawing',id,folder,title,'',updated_at,
              EXISTS(SELECT 1 FROM favorites WHERE drawing_id=drawings.id AND user_id=?2),0
              FROM drawings WHERE workspace_id=?1 AND trash_id IS NULL),
          hits AS MATERIALIZED (
            SELECT kind,id,folder,title,CASE WHEN ?3 AND instr(body,char(0))=0 THEN substr(body,1,200) ELSE body END snippet,
                updated_at,starred,auto_title FROM docs
            WHERE EXISTS(SELECT 1 FROM visible_folders f WHERE f.workspace_id=?1 AND f.name=docs.folder)
            AND (CASE WHEN ?4 IS NOT NULL THEN folder IN (SELECT name FROM subtree)
                WHEN NOT ?3 THEN 1
                WHEN ?5='Favorites' THEN starred
                WHEN ?5='Notes' THEN kind='note'
                WHEN ?5='Drawings' THEN kind='drawing'
                ELSE 1 END)
            ORDER BY CASE WHEN NOT ?6 THEN updated_at END DESC,id DESC,kind LIMIT ?7 OFFSET ?8),
          trail(folder,parent,label,depth) AS (
            SELECT name,parent,coalesce(label,name),0 FROM visible_folders WHERE workspace_id=?1 AND name IN (SELECT folder FROM hits)
            UNION ALL SELECT t.folder,f.parent,coalesce(f.label,f.name),t.depth+1 FROM trail t JOIN visible_folders f
            ON f.workspace_id=?1 AND f.identity=t.parent),
          paths AS (SELECT folder,json_group_array(label ORDER BY depth DESC) path FROM trail GROUP BY folder)
          SELECT kind,id,folder,title,snippet,updated_at,starred,auto_title,path FROM hits JOIN paths USING(folder)
          ORDER BY CASE WHEN NOT ?6 THEN updated_at END DESC,id DESC,kind",
            bind![self.workspace,self.actor,results.term.is_empty(),folder,page.collection,page.title,limit,offset],
            |(kind,id,folder,title,body,updated,starred,auto_title,path):(String,i64,String,String,String,i64,bool,bool,String)|{
                results.push(&title,&body,false,|snippet|json!({
                    "kind":kind,"id":id,"folder":folder,"title":title,"snippet":snippet,
                    "updated":updated,"starred":starred,"autoTitle":auto_title,
                    "path":serde_json::from_str::<Value>(&path).unwrap_or_default()
                }));
            })?;
        Ok(results.finish())
    }
    pub fn insert_folder(&self, name: &str) -> Result<bool> {
        Ok(self.tx.exists("INSERT INTO folders(workspace_id,name) VALUES(?,?) ON CONFLICT(workspace_id,name) DO NOTHING RETURNING 1",bind![self.workspace,name])?)
    }
    pub fn folder_names(&self, prefix: &str) -> Result<Vec<String>> {
        // SQLite LIKE folds ASCII. instr preserves case and literal wildcards.
        Ok(self.tx.orm(async {
            table("visible_folders")
                .filter(col("workspace_id").eq(self.workspace))
                .filter(db::raw!("instr(name, {prefix}) = 1"))
                .order_by("name")
                .pluck("name")
                .await
        })?)
    }
    pub fn each_note(&self, folder: Option<&str>, mut visit: impl FnMut(Note)) -> Result<()> {
        use laravel::stream::TryStreamExt;
        if let Some(name) = folder {
            ensure!(
                self.tx.orm(async {
                    visible_folders(self.workspace)
                        .filter(col("name").eq(name))
                        .exists()
                        .await
                })?,
                "unknown folder"
            );
        }
        self.tx.orm(async {
            let mut query = Note::active(self.workspace);
            if let Some(name) = folder {
                query = query.filter(Note::folder.eq(name));
            }
            let mut rows = query
                .order_by(Note::folder.asc())
                .order_by(Note::id.asc())
                .cursor();
            while let Some(note) = rows.try_next().await? {
                visit(note);
            }
            Ok(())
        })?;
        Ok(())
    }
    pub fn note(&self, id: i64) -> Result<Note> {
        self.tx
            .orm(async {
                Note::active(self.workspace)
                    .filter(Note::id.eq(id))
                    .first()
                    .await
            })?
            .ok_or_else(|| anyhow::anyhow!("note does not exist"))
    }
    pub fn color(&self, name: &str, color: &str) -> Result<()> {
        let changed = self.tx.orm(async {
            Folder::scoped(self.workspace)
                .filter(Folder::name.eq(name))
                .update()
                .color(color)
                .await
        })?;
        ensure!(changed > 0, "unknown folder");
        Ok(())
    }
    pub fn zone(&self, zone: &str) -> Result<()> {
        self.tx.orm(async {
            table("users")
                .filter(col("id").eq(self.actor))
                .update(Values::new().set("time_zone", zone))
                .await
        })?;
        Ok(())
    }
    fn index_text(&self, key: i64, title: &str, body: &str) -> Result<()> {
        if title.is_ascii() && body.is_ascii() && !title.contains('\0') && !body.contains('\0') {
            return Ok(());
        }
        self.tx.execute(
            "INSERT INTO normalized_text VALUES(?,?,?,?)",
            bind![
                key,
                self.workspace,
                title.to_lowercase().replace('\0', "\n"),
                body.to_lowercase().replace('\0', "\n")
            ],
        )?;
        Ok(())
    }
    pub fn reindex(&self, kind: Kind, id: i64) -> Result<()> {
        let (key, sql) = match kind {
            Kind::Note => (
                id,
                "SELECT title,content FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL",
            ),
            Kind::Drawing => (
                -id,
                "SELECT title,'' FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL",
            ),
        };
        let (title, body) = self
            .tx
            .one::<(String, String)>(sql, bind![self.workspace, id])?;
        self.index_text(key, &title, &body)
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
        self.index_text(note.id, title, content)?;
        Ok((note.id, note.revision))
    }
    pub fn insert_drawing(&self, folder: &str, title: &str) -> Result<i64> {
        let id = self
            .tx
            .orm(async {
                Drawing::create()
                    .workspace_id(self.workspace)
                    .folder(folder)
                    .title(title)
                    .scene(r#"{"elements":[]}"#)
                    .await
            })?
            .id;
        self.index_text(-id, title, "")?;
        Ok(id)
    }
    pub fn patch_source(&self, id: i64) -> Result<(String, i64)> {
        let note = self.note(id)?;
        Ok((note.content, note.revision))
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
                "UPDATE notes SET content=?1,title=CASE WHEN auto_title THEN ?5 ELSE title END,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND content<>?1 AND trash_id IS NULL RETURNING revision,title"
            }
            Kind::Drawing => {
                "UPDATE drawings SET scene=?1,revision=revision+1,updated_at=max(updated_at+1,CAST(unixepoch('subsec')*1000 AS INTEGER)) WHERE workspace_id=?2 AND id=?3 AND revision=?4 AND scene<>?1 AND trash_id IS NULL RETURNING revision,title"
            }
        };
        let params = bind![content, self.workspace, id, revision, title];
        if let Some((new, saved_title)) = self.tx.optional::<(i64, String)>(
            sql,
            params
                .into_iter()
                .take(if matches!(kind, Kind::Note) { 5 } else { 4 }),
        )? {
            if kind == Kind::Note {
                self.index_text(id, &saved_title, content)?;
            }
            return Ok(Some(new));
        }
        let same = self.tx.orm(async {
            match kind {
                Kind::Note => {
                    Note::active(self.workspace)
                        .filter(
                            Note::id.eq(id)
                                & Note::revision.eq(revision)
                                & Note::content.eq(content),
                        )
                        .exists()
                        .await
                }
                Kind::Drawing => {
                    Drawing::active(self.workspace)
                        .filter(
                            Drawing::id.eq(id)
                                & Drawing::revision.eq(revision)
                                & Drawing::scene.eq(content),
                        )
                        .exists()
                        .await
                }
            }
        })?;
        Ok(same.then_some(revision))
    }
    pub fn star(&self, kind: Kind, id: i64, starred: bool) -> Result<()> {
        self.document_folder(kind, id)?;
        let key = match kind {
            Kind::Note => "note_id",
            Kind::Drawing => "drawing_id",
        };
        self.tx.orm(async {
            let favorites = table("favorites");
            if starred {
                favorites
                    .insert_or_ignore(
                        Values::new()
                            .set("workspace_id", self.workspace)
                            .set("user_id", self.actor)
                            .set(key, id),
                    )
                    .await
            } else {
                favorites
                    .filter(
                        col("workspace_id").eq(self.workspace)
                            & col("user_id").eq(self.actor)
                            & col(key).eq(id),
                    )
                    .delete()
                    .await
            }
        })?;
        Ok(())
    }
    pub fn rename(&self, kind: Kind, id: i64, title: &str) -> Result<()> {
        let changed = self.tx.orm(async {
            match kind {
                Kind::Note => {
                    Note::active(self.workspace)
                        .filter(Note::id.eq(id))
                        .update()
                        .title(title)
                        .auto_title(false)
                        .await
                }
                Kind::Drawing => {
                    Drawing::active(self.workspace)
                        .filter(Drawing::id.eq(id))
                        .update()
                        .title(title)
                        .await
                }
            }
        })?;
        ensure!(changed > 0, "unknown document");
        self.reindex(kind, id)
    }
    pub fn move_to(&self, kind: Kind, id: i64, folder: &str) -> Result<()> {
        let changed = self.tx.orm(async {
            match kind {
                Kind::Note => {
                    Note::active(self.workspace)
                        .filter(Note::id.eq(id))
                        .update()
                        .folder(folder)
                        .await
                }
                Kind::Drawing => {
                    Drawing::active(self.workspace)
                        .filter(Drawing::id.eq(id))
                        .update()
                        .folder(folder)
                        .await
                }
            }
        })?;
        ensure!(changed == 1, "unknown document");
        Ok(())
    }
    pub fn duplicate(&self, kind: Kind, id: i64, title: &str) -> Result<i64> {
        let sql = match kind {
            Kind::Note => {
                "INSERT INTO notes(workspace_id,folder,title,content) SELECT workspace_id,folder,?,content FROM notes WHERE workspace_id=? AND id=? AND trash_id IS NULL AND folder IN (SELECT name FROM visible_folders WHERE workspace_id=?2) RETURNING id"
            }
            Kind::Drawing => {
                "INSERT INTO drawings(workspace_id,folder,title,scene) SELECT workspace_id,folder,?,scene FROM drawings WHERE workspace_id=? AND id=? AND trash_id IS NULL AND folder IN (SELECT name FROM visible_folders WHERE workspace_id=?2) RETURNING id"
            }
        };
        let new = self.tx.one::<i64>(sql, bind![title, self.workspace, id])?;
        self.tx.orm(async {
            match kind {
                Kind::Note => {
                    table("note_attachments")
                        .insert_using(
                            ["workspace_id", "note_id", "attachment_id"],
                            table("note_attachments")
                                .select(("workspace_id", db::expr(new), "attachment_id"))
                                .filter(
                                    col("workspace_id").eq(self.workspace) & col("note_id").eq(id),
                                ),
                        )
                        .await
                }
                Kind::Drawing => {
                    table("drawing_attachments")
                        .insert_using(
                            ["workspace_id", "drawing_id", "file_id", "attachment_id"],
                            table("drawing_attachments")
                                .select(("workspace_id", db::expr(new), "file_id", "attachment_id"))
                                .filter(
                                    col("workspace_id").eq(self.workspace)
                                        & col("drawing_id").eq(id),
                                ),
                        )
                        .await
                }
            }
        })?;
        self.reindex(kind, new)?;
        Ok(new)
    }
}

impl Store<'_> {
    pub fn board(&self, id: i64) -> Result<(String, String, i64, Value)> {
        let row = self
            .tx
            .orm(async {
                Drawing::active(self.workspace)
                    .filter(Drawing::id.eq(id))
                    .first()
                    .await
            })?
            .ok_or(crate::storage::Error::Missing)?;
        Ok((
            row.folder,
            row.title,
            row.revision,
            serde_json::from_str(&row.scene)?,
        ))
    }
    pub fn board_titles(&self) -> Result<Vec<(i64, String, String)>> {
        Ok(self.tx.orm(async {
            table("drawings")
                .select(["id", "folder", "title"])
                .filter(
                    col("workspace_id").eq(self.workspace)
                        & col("trash_id").is_null()
                        & col("folder").is_in(visible_folders(self.workspace)),
                )
                .latest("updated_at")
                .latest("id")
                .get()
                .await
        })?)
    }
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
        let (source, kind, body, auto, key) = match kind {
            Kind::Note => (
                "notes as n",
                "note",
                "n.content",
                col("n.auto_title"),
                "favorites.note_id",
            ),
            Kind::Drawing => (
                "drawings as n",
                "drawing",
                "n.scene",
                db::expr(false),
                "favorites.drawing_id",
            ),
        };
        let retention = super::RETENTION;
        let (title, content, created, updated, revision, auto_title, starred, folder, trash_id,path): (
            String,
            String,
            i64,
            i64,
            i64,
            bool,
            bool,
            String,
            Option<i64>, String,
        ) = self
            .tx
            .orm(async {
                let active = col("n.trash_id").is_null()
                    & col("n.folder").is_in(visible_folders(self.workspace));
                let readable = if trash {
                    active | db::raw!("trash.deleted_at > unixepoch() - {retention}")
                } else {
                    active
                };
                table(source)
                    .left_join(
                        "trash",
                        col("trash.id").eq(col("n.trash_id"))
                            & col("trash.workspace_id").eq(col("n.workspace_id")),
                    )
                    .left_join(
                        "favorites",
                        col(key).eq(col("n.id"))
                            & col("favorites.user_id").eq(self.actor)
                            & col("favorites.workspace_id").eq(col("n.workspace_id")),
                    )
                    .filter(
                        col("n.id").eq(id) & col("n.workspace_id").eq(self.workspace) & readable,
                    )
                    .select((
                        "n.title",
                        body,
                        "n.created_at",
                        "n.updated_at",
                        "n.revision",
                        auto,
                        db::raw!("favorites.user_id IS NOT NULL"),
                        db::raw!("coalesce(n.folder,trash.folder)"),
                        "n.trash_id",
                        db::raw!("CASE WHEN n.trash_id IS NOT NULL THEN
                           (WITH RECURSIVE lineage(label,parent,depth) AS (
                             SELECT label,parent,0 FROM recovery_folders WHERE workspace_id=n.workspace_id AND identity=trash.identity
                             UNION ALL SELECT r.label,r.parent,l.depth+1 FROM lineage l JOIN recovery_folders r
                               ON r.workspace_id=n.workspace_id AND r.identity=l.parent)
                            SELECT CASE WHEN count(*)=0 THEN json_array(trash.folder) ELSE json_group_array(label ORDER BY depth DESC) END FROM lineage)
                           ELSE (WITH RECURSIVE path(label,parent,depth) AS (
                            SELECT coalesce(label,name),parent,0 FROM visible_folders WHERE workspace_id=n.workspace_id AND name=n.folder
                            UNION ALL SELECT coalesce(f.label,f.name),f.parent,p.depth+1 FROM path p JOIN visible_folders f
                              ON f.workspace_id=n.workspace_id AND f.identity=p.parent)
                          SELECT json_group_array(label ORDER BY depth DESC) FROM path) END"),
                    ))
                    .first()
                    .await
            })?
            .ok_or(crate::storage::Error::Missing)?;
        Ok(
            json!({"kind":kind,"id":id,"title":title,"content":content,"created":created,"updated":updated,"revision":revision,"autoTitle":auto_title,"starred":starred,"folder":folder,"trashId":trash_id,"path":serde_json::from_str::<Value>(&path)?}),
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
