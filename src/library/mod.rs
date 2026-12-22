pub mod drawings;
pub mod policy;
use policy::Permission;
mod pages;
mod repository;
mod targets;
use targets::Targets;
mod trash_repository;
mod tree_repository;
const RETENTION: i64 = 31 * 24 * 3600;
use crate::notes::{Notebook, validate_folder};
use anyhow::{Result, ensure};
use repository::Store;

use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Note,
    Drawing,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    TrashFolder {
        folder: String,
    },
    Trash {
        kind: Kind,
        id: i64,
    },
    Restore {
        id: i64,
    },
    Purge {
        id: i64,
    },
    Folder {
        name: String,
    },
    Subfolder {
        parent: String,
        name: String,
    },
    MoveFolder {
        folder: String,
        parent: Option<String>,
    },
    RenameFolder {
        folder: String,
        name: String,
    },
    Color {
        folder: String,
        color: String,
    },
    TimeZone {
        zone: String,
    },
    Create {
        kind: Kind,
        folder: String,
        title: String,
    },
    Save {
        kind: Kind,
        id: i64,
        revision: i64,
        content: String,
    },
    Star {
        kind: Kind,
        id: i64,
        starred: bool,
    },
    Rename {
        kind: Kind,
        id: i64,
        title: String,
    },
    Move {
        kind: Kind,
        id: i64,
        folder: String,
    },
    Duplicate {
        kind: Kind,
        id: i64,
        title: String,
    },
}

#[derive(Debug)]
pub struct Conflict;
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("document revision changed")
    }
}
impl std::error::Error for Conflict {}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    #[serde(skip)]
    cancelled: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    children: Option<String>,
    cursor: Option<String>,
    navigation: Option<bool>,
    scoped: bool,
    offset: u32,
    focus: Option<i64>,
    query: String,
    folder: Option<String>,
    collection: String,
    title: bool,
}

pub struct Library(pub Notebook);
impl Library {
    #[cfg(test)]
    pub fn snapshot(&self) -> Result<Value> {
        self.page(Page::default())
    }
    pub fn page(&self, page: Page) -> Result<Value> {
        let db = self.0.connect()?;
        let tx = db.transaction()?;
        let store = Store {
            tx: &tx,
            actor: self.0.actor,
            workspace: self.0.workspace_id,
        };
        let (role, address) = self.0.authorize(&tx, Permission::Read)?;

        if let Some(parent) = page.children.as_deref() {
            let folders = store.children(Some(parent))?;
            tx.commit()?;
            return Ok(json!({"folders":folders}));
        }
        let mut documents = store.documents(&page)?;
        let more = documents.len() > 50;
        documents.truncate(50);
        let cursor = more.then(|| store.cursor(&page, &documents[49]));
        let browsing = page.collection == "Trash";
        let count = if self.0.access.is_none() && role >= Permission::Edit {
            store.trash_count()?
        } else {
            0
        };
        let mut trash = if count > 0 && browsing {
            store.trash(&page)?
        } else {
            vec![]
        };
        let trash_more = trash.len() > 50;
        trash.truncate(50);
        for doc in documents.iter_mut().chain(
            trash
                .iter_mut()
                .flat_map(|entry| entry["documents"].as_array_mut().unwrap()),
        ) {
            let category = if doc["kind"] == "note" {
                "notes"
            } else {
                "drawings"
            };
            doc["url"] = json!(format!("{address}/{category}/{}", doc["id"]));
        }
        let role = match role {
            Permission::Read => "viewer",
            Permission::Edit => "editor",
            Permission::Admin => "admin",
        };
        let folders = if page.navigation == Some(false) {
            vec![]
        } else {
            store.children(None)?
        };
        let result = json!({"folders":folders,"cursor":cursor,"documents":documents,"trash":trash,"trashCount":count,"trashMore":trash_more,"more":more,"role":role,"address":address});
        tx.commit()?;
        Ok(result)
    }
    pub fn execute(&self, command: Command) -> Result<Value> {
        // Browser-only commands include workspace-wide operations. Tool
        // actions enter through Notebook with their own exact-folder checks.
        ensure!(self.0.access.is_none(), policy::Denied);
        self.0.mutate(command.permission(), |store, address| {
            self.apply(command, store, address)
        })
    }

    fn apply(&self, command: Command, store: Store<'_>, address: &str) -> Result<Value> {
        let mut target = match &command {
            Command::Create { kind, .. } | Command::Duplicate { kind, .. } => Some((*kind, None)),
            Command::Save { kind, id, .. }
            | Command::Rename { kind, id, .. }
            | Command::Star { kind, id, .. }
            | Command::Move { kind, id, .. }
            | Command::Trash { kind, id } => Some((*kind, Some(*id))),
            _ => None,
        };
        if let Some((kind, Some(id))) = target
            && !matches!(command, Command::Trash { .. } | Command::Star { .. })
        {
            store.document_folder(kind, id)?;
        }
        if let Command::Purge { id } = &command {
            store.recoverable(*id)?;
        }
        let mut result = json!({});
        match command {
            Command::TrashFolder { folder } => store.discard_branch(&folder)?,
            Command::Trash { kind, id } => {
                store.discard(&store.document_folder(kind, id)?, kind, id)?
            }
            Command::Purge { id } => store.purge(id)?,
            Command::Restore { id } => {
                let (original, color, key) = store.recoverable(id)?;
                let (kind, doc) = store.trashed_document(id)?;
                let name = store.restore_folder(&key, &original, &color)?;
                store.restore(id, &name)?;
                store.reindex(kind, doc)?;
                target = Some((kind, Some(doc)));
                result = json!({"id":doc,"folder":name});
            }
            Command::Folder { name } => {
                validate_folder(&name)?;
                ensure!(
                    store.insert_folder(&name)?,
                    crate::storage::Error::Constraint("duplicate folder")
                );
                result = json!({"folder":name});
            }
            Command::Subfolder { parent, name } => {
                validate_folder(&name)?;
                result = json!({"folder":store.subfolder(&parent,&name)?});
            }
            Command::MoveFolder { folder, parent } => {
                result = json!({"folder":store.move_folder(&folder,parent.as_deref())?});
            }
            Command::RenameFolder { folder, name } => {
                validate_folder(&name)?;
                result = json!({"folder":store.rename_folder(&folder,&name)?});
            }
            Command::Color { folder, color } => store.color(&folder, &color)?,
            Command::TimeZone { zone } => {
                ensure!(
                    zone.len() <= 100 && jiff::tz::TimeZone::get(&zone).is_ok(),
                    "unknown time zone"
                );
                store.zone(&zone)?;
            }
            Command::Create {
                kind,
                folder,
                title,
            } => {
                validate_folder(&folder)?;
                let (id, revision) = match kind {
                    Kind::Note => {
                        let auto = title.trim().is_empty();
                        self.0.create_note(
                            &store,
                            &folder,
                            if auto { "Untitled" } else { &title },
                            auto,
                            "",
                        )?
                    }
                    Kind::Drawing => {
                        ensure!(!title.trim().is_empty(), "missing title");
                        store.insert_folder(&folder)?;
                        (store.insert_drawing(&folder, &title)?, 1)
                    }
                };
                result = json!({"id":id,"revision":revision});
            }
            Command::Save {
                kind,
                id,
                revision,
                content,
            } => match kind {
                Kind::Drawing => {
                    result = drawings::write(
                        &self.0,
                        &store,
                        id,
                        revision,
                        serde_json::from_str(&content)?,
                        drawings::links(&store.board(id)?.3)?,
                        address,
                    )?
                }
                Kind::Note => {
                    let new = write_note(&self.0, &store, id, revision, &content, None)?;
                    result = json!({"revision":new});
                }
            },
            Command::Star { kind, id, starred } => store.star(kind, id, starred)?,
            Command::Rename { kind, id, title } => {
                ensure!(!title.trim().is_empty(), "missing title");
                store.rename(kind, id, &title)?;
            }
            Command::Move { kind, id, folder } => {
                validate_folder(&folder)?;
                store.move_to(kind, id, &folder)?;
            }
            Command::Duplicate { kind, id, title } => {
                ensure!(!title.trim().is_empty(), "missing title");
                result = json!({"id":store.duplicate(kind,id,&title)?});
            }
        }
        if let Some((kind, id)) = target {
            let category = if kind == Kind::Note {
                "notes"
            } else {
                "drawings"
            };
            if let Some(id) = id.or_else(|| result["id"].as_i64()) {
                result["url"] = json!(format!("{address}/{category}/{id}"));
            }
        }
        Ok(result)
    }
}

impl Notebook {
    // All document mutations authorize and persist in the same writer snapshot.
    fn mutate<T>(
        &self,
        permission: Permission,
        action: impl FnOnce(Store<'_>, &str) -> Result<T>,
    ) -> Result<T> {
        let tx = self.connect()?.write()?;
        let (_, address) = self.authorize(&tx, permission)?;
        let result = action(self.store(&tx), &address)?;
        tx.commit()?;
        Ok(result)
    }

    fn store<'a>(&self, tx: &'a crate::storage::Session) -> Store<'a> {
        Store {
            tx,
            actor: self.actor,
            workspace: self.workspace_id,
        }
    }

    pub fn create_folder(&self, folder: &str) -> Result<Value> {
        validate_folder(folder)?;
        self.mutate(Permission::Edit, |store, _| {
            ensure!(Self::unrestricted(store.tx)?, "unavailable");
            ensure!(store.insert_folder(folder)?, "already_exists: {folder}");
            Ok(json!({"folder":folder}))
        })
    }

    pub fn folders(&self, prefix: &str) -> Result<Vec<String>> {
        let (db, _) = self.tool_read()?;
        self.store(&db).folder_names(prefix)
    }

    pub fn read(&self, note_id: i64, offset: usize, limit: usize) -> Result<Value> {
        ensure!(offset > 0 && limit > 0, "offset and limit must be positive");
        let (db, address) = self.tool_read()?;
        let repository::Note {
            folder,
            content: source,
            title,
            created_ms: created_at,
            updated_ms: updated_at,
            revision,
            ..
        } = self.store(&db).note(note_id)?;
        let mut content = String::new();
        let mut end = None;
        let mut total = 0;
        for (i, line) in source.lines().enumerate() {
            total = i + 1;
            if total >= offset && total - offset < limit {
                use std::fmt::Write;
                writeln!(content, "{total}\t{line}")?;
                end = Some(total);
            }
        }
        Ok(
            json!({"folder":folder,"note_id":note_id,"url":format!("{address}/notes/{note_id}"),"revision":revision,"title":title,"content":content,"totalLines":total,"createdAt":created_at,"updatedAt":updated_at,
            "startLine":end.map(|_| offset),"endLine":end}),
        )
    }

    fn create_note(
        &self,
        store: &Store<'_>,
        folder: &str,
        title: &str,
        auto: bool,
        content: &str,
    ) -> Result<(i64, i64)> {
        store.insert_folder(folder)?;
        let (id, revision) = store.insert_note(folder, title, auto, content)?;
        if !content.is_empty() {
            crate::images::new_note_refs(store.tx, self, id, content)?;
        }
        Ok((id, revision))
    }

    pub fn create(&self, folder: &str, title: Option<&str>, content: &str) -> Result<Value> {
        validate_folder(folder)?;
        self.mutate(Permission::Edit, |store, address| {
            self.allow_destination(store.tx, folder)?;
            let (note_id, revision) =
                self.create_note(&store, folder, title.unwrap_or("Untitled"), false, content)?;
            let url = format!("{address}/notes/{note_id}");
            Ok(json!({"folder":folder,"note_id":note_id,"revision":revision,"url":url}))
        })
    }

    pub(crate) fn visit_notes(
        &self,
        folder: Option<&str>,
        mut visit: impl FnMut(&str, repository::Note),
    ) -> Result<()> {
        let (db, address) = self.tool_read()?;
        if let Some(name) = folder {
            validate_folder(name)?;
        }
        self.store(&db)
            .each_note(folder, |note| visit(&address, note))
    }
    pub fn edit(&self, note_id: i64, revision: i64, patch: &str) -> Result<Value> {
        let hunks = crate::patch::parse(patch)?;
        self.mutate(Permission::Edit, |store, address| {
            let (source, current) = store.patch_source(note_id)?;
            if current != revision {
                return Err(Conflict.into());
            }
            let updated = crate::patch::apply(&source, &hunks)?;
            let revision = write_note(self, &store, note_id, revision, &updated, Some(&source))?;
            let url = format!("{address}/notes/{note_id}");

            Ok(json!({"note_id":note_id,"url":url,"revision":revision,"hunksApplied":hunks.len()}))
        })
    }
}

fn write_note(
    repo: &Notebook,
    store: &Store<'_>,
    id: i64,
    revision: i64,
    content: &str,
    previous_tool_content: Option<&str>,
) -> Result<i64> {
    let new = store
        .save(Kind::Note, id, revision, content, &first_line(content))?
        .ok_or(Conflict)?;
    if new != revision {
        crate::images::note_refs(
            store.tx,
            store.workspace,
            id,
            content,
            repo.origin(),
            previous_tool_content.map(|source| (repo, source)),
        )?;
    }
    Ok(new)
}

pub(crate) fn first_line(text: &str) -> String {
    let line = text.split(['\r', '\n']).next().unwrap_or("").trim();
    let body = line.trim_start_matches('#');
    let title = if (1..=6).contains(&(line.len() - body.len()))
        && (body.is_empty() || body.starts_with(char::is_whitespace))
    {
        let stripped = body.trim_end_matches('#');
        if stripped.ends_with(char::is_whitespace) {
            stripped.trim()
        } else {
            body.trim()
        }
    } else {
        line
    };
    if title.is_empty() {
        "Untitled".into()
    } else {
        title.chars().take(100).collect()
    }
}

#[cfg(test)]
mod tests;

pub async fn maintain(repo: std::sync::Arc<crate::notes::Repository>) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let repo = repo.clone();
        if !matches!(
            tokio::task::spawn_blocking(move || {
                let mut db = repo.connect()?;
                while trash_repository::expire_batch(&mut db)? == 100 {}
                crate::secrets::expire(&db)?;
                while crate::images::sweep(&mut db, RETENTION)? == 100 {}
                Ok::<_, anyhow::Error>(())
            })
            .await,
            Ok(Ok(()))
        ) {
            eprintln!("Notebook retention cleanup failed. Retrying next hour.");
        }
    }
}

impl Library {
    pub fn read(&self, category: &str, id: i64) -> Result<Value> {
        let kind = match category {
            "notes" => Kind::Note,
            "drawings" => Kind::Drawing,
            _ => anyhow::bail!("missing document"),
        };
        let db = self.0.connect()?;
        let tx = db.transaction()?;
        let (role, address) = self.0.authorize(&tx, Permission::Read)?;
        let store = Store {
            tx: &tx,
            actor: self.0.actor,
            workspace: self.0.workspace_id,
        };
        let mut doc = store.document(
            kind,
            id,
            self.0.access.is_none() && role >= Permission::Edit,
        )?;

        if kind == Kind::Drawing {
            let mut scene: Value = serde_json::from_str(doc["content"].as_str().unwrap())?;
            let targets = Targets::scene(&store, self.0.origin(), &scene, true)?;
            drawings::redact_cards(&targets, &mut scene, Some(self.0.origin()))?;
            let mut cards = Vec::new();
            for element in scene["elements"].as_array().unwrap() {
                let link = element["link"].as_str().unwrap_or_default();
                if let Some(note) = targets.internal(self.0.origin(), link)
                    && let Some((title, snippet)) = targets.preview(note)
                {
                    cards.push(json!({"id":note,"kind":"note","sourceLink":link,"title":title,"snippet":snippet,"url":linked_url(&address,note,link)}));
                }
            }
            doc["cards"] = json!(cards);
            doc["content"] = json!(scene.to_string());
        } else {
            use pulldown_cmark::{Event, Parser, Tag};
            let mut links = serde_json::Map::new();
            let destinations: Vec<_> = Parser::new_ext(
                doc["content"].as_str().unwrap_or_default(),
                pulldown_cmark::Options::ENABLE_TABLES,
            )
            .filter_map(|event| match event {
                Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url),
                _ => None,
            })
            .collect();
            let targets = Targets::load(
                &store,
                self.0.origin(),
                destinations.iter().map(|url| (url.as_ref(), None)),
                false,
            )?;
            for dest_url in destinations {
                if let Some(note) = targets.internal(self.0.origin(), &dest_url)
                    && targets.active(note)
                {
                    links.insert(
                        dest_url.to_string(),
                        json!(linked_url(&address, note, &dest_url)),
                    );
                }
            }
            doc["links"] = Value::Object(links);
        }
        doc["url"] = json!(format!("{address}/{category}/{id}"));
        Ok(doc)
    }
}

fn linked_url(address: &str, note: i64, raw: &str) -> String {
    let suffix = raw.find(['?', '#']).map_or("", |i| &raw[i..]);
    format!("{address}/notes/{note}{suffix}")
}
