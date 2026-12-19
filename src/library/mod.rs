mod repository;
use crate::notes::{Notebook, validate_folder};
use anyhow::{Result, ensure};
use repository::Store;
use rusqlite::TransactionBehavior;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Note,
    Drawing,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Folder {
        name: String,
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

pub struct Library(pub Notebook);
impl Library {
    pub fn snapshot(&self) -> Result<Value> {
        let mut db = self.0.connect()?;
        let tx = db.transaction()?;
        let store = Store {
            tx: &tx,
            user: self.0.user_id,
        };
        let result = json!({"folders":store.folders()?,"documents":store.documents()?,"trash":[]});
        tx.commit()?;
        Ok(result)
    }
    pub fn execute(&self, command: Command) -> Result<Value> {
        let mut db = self.0.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let store = Store {
            tx: &tx,
            user: self.0.user_id,
        };
        let mut result = json!({});
        match command {
            Command::Folder { name } => {
                validate_folder(&name)?;
                store.folder(&name, false)?;
            }
            Command::RenameFolder { folder, name } => {
                validate_folder(&name)?;
                store.rename_folder(&folder, &name)?;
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
                store.folder(&folder, true)?;
                let auto = matches!(kind, Kind::Note) && title.trim().is_empty();
                ensure!(auto || !title.trim().is_empty(), "missing title");
                let id =
                    store.create(kind, &folder, if auto { "Untitled" } else { &title }, auto)?;
                result = json!({"id":id,"revision":1});
            }
            Command::Save {
                kind,
                id,
                revision,
                content,
            } => {
                let title = match kind {
                    Kind::Note => first_line(&content),
                    Kind::Drawing => {
                        let scene: Value = serde_json::from_str(&content)?;
                        ensure!(
                            scene["elements"].is_array() && scene.get("files").is_none(),
                            "invalid scene"
                        );
                        String::new()
                    }
                };
                let Some(new) = store.save(kind, id, revision, &content, &title)? else {
                    return Err(Conflict.into());
                };
                result = json!({"revision":new});
            }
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
        tx.commit()?;
        Ok(result)
    }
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
