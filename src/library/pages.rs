use super::{Page, repository::Store};
use crate::storage::bind;
use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(crate) struct CancelPage(Arc<AtomicBool>);

impl Drop for CancelPage {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Page {
    pub(crate) fn cancel_on_drop(&mut self) -> CancelPage {
        let cancelled = Arc::new(AtomicBool::new(false));
        self.cancelled = Some(cancelled.clone());
        CancelPage(cancelled)
    }

    fn cancelled(&self) -> bool {
        self.cancelled
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }
}

impl Store<'_> {
    fn scope(&self, page: &Page) -> u64 {
        let mut h = DefaultHasher::new();
        (
            self.workspace,
            self.actor,
            &page.folder,
            if page.collection.is_empty() {
                "All documents"
            } else {
                &page.collection
            },
            page.title,
            page.scoped,
            &page.query,
        )
            .hash(&mut h);
        h.finish()
    }

    pub fn cursor(&self, page: &Page, last: &Value) -> String {
        let id = last["id"].as_i64().unwrap();
        let key = if last["kind"] == "drawing" { -id } else { id };
        let title = if page.title {
            last["title"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .replace('\0', "\n")
        } else {
            String::new()
        };
        // Snapshot the original sort key. A rename or deletion between pages
        // must not move the cursor or expose information about another record.
        URL_SAFE_NO_PAD.encode(json!([self.scope(page), last["updated"], key, title]).to_string())
    }

    pub fn documents(&self, page: &Page) -> Result<Vec<Value>> {
        if page.collection == "Trash" {
            return Ok(Vec::new());
        }
        let (updated, key, boundary) = if let Some(token) = &page.cursor {
            ensure!(page.offset == 0, "invalid cursor");
            let (scope, time, key, boundary): (u64, i64, i64, String) =
                serde_json::from_slice(&URL_SAFE_NO_PAD.decode(token)?)?;
            ensure!(
                scope == self.scope(page) && key != 0 && key != i64::MIN,
                "invalid cursor"
            );
            (time, key, boundary)
        } else {
            (i64::MAX, 0, String::new())
        };
        let term = page.query.trim().to_lowercase();
        let grams = trigrams(&term);
        let folder = page
            .folder
            .as_deref()
            .filter(|_| term.is_empty() || page.scoped);
        let sql = statement(page.title, folder.is_some(), !grams.is_empty());
        // The first window bounds work for dense roots. Sparse branches
        // continue via the child index and selective searches via FTS.
        let window = if !page.title && (folder.is_some() || !grams.is_empty()) {
            128
        } else {
            0
        };
        let limit = if term.is_empty() {
            i64::from(page.offset) + 51
        } else {
            -1
        };
        let mut rows = Vec::new();
        let mut skip = page.offset;
        let mut error = None;
        let mut values = bind![
            self.workspace,
            self.actor,
            folder,
            page.collection,
            term.is_empty(),
            grams,
            updated,
            key,
            window,
            limit
        ];
        if page.title {
            values[6] = crate::storage::value(boundary);
        }
        ensure!(!page.cancelled(), "Request cancelled");
        self.tx.each_while(sql,values,
          |row:Hit|{
            if page.cancelled(){return false;}
            let Some(snippet)=snippet(&row.title,&row.body,&term) else{return true;};
            if skip>0{skip-=1;return true;}
            let path=match serde_json::from_str::<Vec<(String,String)>>(&row.trail){
                Ok(path)=>path,
                Err(e)=>{error=Some(e);return false;}
            };
            let (ids,labels):(Vec<_>,Vec<_>)=path.into_iter().unzip();
            rows.push(json!({"kind":row.kind,"id":row.id,"folder":row.folder,"title":row.title,
                "snippet":snippet,"updated":row.updated,"starred":row.starred,"autoTitle":row.auto_title,
                "path":labels,"pathIds":ids}));
            rows.len()<51
          })?;
        ensure!(!page.cancelled(), "Request cancelled");
        if let Some(e) = error {
            return Err(e.into());
        }
        Ok(rows)
    }
}

#[derive(laravel::db::FromRow)]
struct Hit {
    kind: String,
    id: i64,
    folder: String,
    title: String,
    body: String,
    updated: i64,
    starred: bool,
    auto_title: bool,
    trail: String,
}

// A bounded set of quoted trigrams is only a candidate filter. In particular,
// two fields or two distant parts of a note can contain all the same grams.
fn trigrams(term: &str) -> String {
    let chars: Vec<_> = term.replace('\0', "\n").chars().take(66).collect();
    chars
        .windows(3)
        .map(|w| format!("\"{}\"", w.iter().collect::<String>().replace('"', "\"\"")))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn snippet(title: &str, body: &str, term: &str) -> Option<String> {
    let start = if term.is_empty() {
        0
    } else if let Some(pos) = body.to_lowercase().find(term) {
        let mut bytes = 0;
        body.chars()
            .take_while(|c| {
                bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                bytes <= pos
            })
            .count()
            .saturating_sub(24)
    } else if title.to_lowercase().contains(term) {
        0
    } else {
        return None;
    };
    Some(body.chars().skip(start).take(200).collect())
}

// Compose only static statements. A bare scope predicate lets SQLite choose
// between the per-folder index and the workspace recency index. Sort keys
// before fetching Markdown, then stop the Laravel cursor after one lookahead.
fn statement(title: bool, folder: bool, indexed: bool) -> &'static str {
    macro_rules! query {
        ($ni:literal,$di:literal,$scope:literal,$note:literal,$drawing:literal,$sort:literal,$dsort:literal,$seek:literal,$order:literal) => {
        concat!("WITH RECURSIVE subtree(name,identity) AS (
           SELECT name,identity FROM visible_folders WHERE workspace_id=?1 AND name=?3
           UNION ALL SELECT f.name,f.identity FROM subtree t CROSS JOIN folders f INDEXED BY folder_children
             ON f.workspace_id=?1 AND f.parent=t.identity
             WHERE EXISTS(SELECT 1 FROM visible_folders v WHERE v.workspace_id=?1 AND v.name=f.name)),
         recent(kind,id,folder,updated) AS MATERIALIZED (
           SELECT 'note' kind,id,folder,updated_at updated FROM notes
           WHERE workspace_id=?1 AND trash_id IS NULL AND updated_at<=?7 AND (?8=0 OR updated_at<?7 OR id<abs(?8) OR (id=abs(?8) AND ?8<0))
           UNION ALL SELECT 'drawing',id,folder,updated_at FROM drawings
           WHERE workspace_id=?1 AND trash_id IS NULL AND updated_at<=?7 AND (?8=0 OR updated_at<?7 OR id<abs(?8))
           ORDER BY updated DESC,id DESC,kind LIMIT ?9),
         front AS MATERIALIZED (
           SELECT kind,id,folder,updated,CASE WHEN kind='note' THEN EXISTS(SELECT 1 FROM favorites WHERE note_id=r.id AND user_id=?2)
             ELSE EXISTS(SELECT 1 FROM favorites WHERE drawing_id=r.id AND user_id=?2) END starred
           FROM recent r WHERE EXISTS(
             WITH RECURSIVE ancestors(name,parent) AS (
               SELECT name,parent FROM visible_folders WHERE workspace_id=?1 AND name=r.folder
               UNION ALL SELECT f.name,f.parent FROM ancestors a CROSS JOIN visible_folders f
                 ON f.workspace_id=?1 AND f.identity=a.parent)
             SELECT 1 FROM ancestors WHERE ?3 IS NULL OR name=?3)
           ORDER BY updated DESC,id DESC,kind),
         candidates(key) AS MATERIALIZED (
           SELECT rowid FROM document_grams WHERE document_grams MATCH ?6
           UNION ALL SELECT key FROM document_index WHERE workspace_id=?1 AND folded IS NULL),
         keys(kind,id,folder,updated,starred,sort) AS (
           SELECT 'note',id,folder,updated_at,EXISTS(SELECT 1 FROM favorites WHERE user_id=?2 AND note_id=n.id),",
           $sort," FROM notes n ",$ni," WHERE workspace_id=?1 AND trash_id IS NULL AND id NOT IN (SELECT id FROM recent WHERE kind='note') ",$scope,$note,"
           UNION ALL SELECT 'drawing',id,folder,updated_at,EXISTS(SELECT 1 FROM favorites WHERE user_id=?2 AND drawing_id=n.id),",
           $dsort," FROM drawings n ",$di," WHERE workspace_id=?1 AND trash_id IS NULL AND id NOT IN (SELECT id FROM recent WHERE kind='drawing') ",$scope,$drawing,"),
         ordered AS (
           SELECT * FROM keys k WHERE EXISTS(SELECT 1 FROM visible_folders f WHERE f.workspace_id=?1 AND f.name=k.folder)
           AND (NOT ?5 OR ?3 IS NOT NULL OR CASE ?4 WHEN 'Favorites' THEN starred WHEN 'Notes' THEN kind='note' WHEN 'Drawings' THEN kind='drawing' ELSE 1 END)
           AND ",$seek," ORDER BY ",$order,",id DESC,kind LIMIT ?10),
         stream AS (
           SELECT kind,id,folder,updated,starred FROM front
           UNION ALL SELECT kind,id,folder,updated,starred FROM ordered LIMIT ?10)
         SELECT k.kind,k.id,k.folder,coalesce(n.title,d.title) title,
           CASE WHEN n.id IS NULL THEN '' WHEN ?5 AND instr(n.content,char(0))=0 THEN substr(n.content,1,200) ELSE n.content END body,
           k.updated,k.starred,coalesce(n.auto_title,0) auto_title,
           (WITH RECURSIVE trail(identity,label,parent,depth) AS (
              SELECT identity,coalesce(label,name),parent,0 FROM visible_folders WHERE workspace_id=?1 AND name=k.folder
              UNION ALL SELECT f.identity,coalesce(f.label,f.name),f.parent,t.depth+1 FROM trail t CROSS JOIN visible_folders f
                ON f.workspace_id=?1 AND f.identity=t.parent)
            SELECT json_group_array(json_array(identity,label) ORDER BY depth DESC) FROM trail) trail
         FROM stream k LEFT JOIN notes n ON k.kind='note' AND n.id=k.id AND n.workspace_id=?1
         LEFT JOIN drawings d ON k.kind='drawing' AND d.id=k.id AND d.workspace_id=?1")
        }
    }
    macro_rules! ordered {
        ($ni:literal,$di:literal,$scope:literal,$note:literal,$drawing:literal) => {
         if title{
           query!($ni,$di,$scope,$note,$drawing,
            "coalesce((SELECT folded FROM document_index WHERE key=n.id),lower(n.title))",
            "coalesce((SELECT folded FROM document_index WHERE key=-n.id),lower(n.title))",
            "(?8=0 OR sort>?7 OR
                (sort=?7 AND
                 (id<abs(?8) OR (id=abs(?8) AND ?8<0 AND kind='note'))))","sort")
         }else{
           query!($ni,$di,$scope,$note,$drawing,"0","0",
            "updated<=?7 AND (?8=0 OR updated<?7 OR id<abs(?8) OR (id=abs(?8) AND ?8<0 AND kind='note'))","updated DESC")
         }
        }
    }
    macro_rules! filtered {
        ($scope:literal) => {
            if indexed {
                ordered!(
                    "NOT INDEXED",
                    "NOT INDEXED",
                    $scope,
                    " AND id IN (SELECT key FROM candidates WHERE key>0)",
                    " AND id IN (SELECT -key FROM candidates WHERE key<0)"
                )
            } else {
                if folder {
                    ordered!(
                        "INDEXED BY notes_by_folder",
                        "INDEXED BY drawings_by_folder",
                        $scope,
                        "",
                        ""
                    )
                } else {
                    ordered!("", "", $scope, "", "")
                }
            }
        };
    }
    if folder {
        filtered!(" AND folder IN (SELECT name FROM subtree)")
    } else {
        filtered!("")
    }
}
