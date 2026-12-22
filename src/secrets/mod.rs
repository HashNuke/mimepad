mod repository;
#[cfg(test)]
mod tests;

use crate::{
    accounts,
    issuer::{hash, secret},
    library::policy::{Denied, Permission},
    notes::Notebook,
};
use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use repository::Store;
pub use repository::expire;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    id: String,
    payload: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    folder: String,
    uid: String,
    kind: String,
    title: String,
    revision: i64,
    payload: String,
    files: Vec<String>,
    uploads: Vec<Upload>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    Folders,
    CreateFolder {
        folder: String,
        name: String,
        salt: String,
        wrapped: String,
    },
    Page {
        folder: String,
        cursor: Option<String>,
        #[serde(default)]
        scan: bool,
        #[serde(default)]
        trash: bool,
    },
    Check {
        folder: String,
    },
    Locate {
        kind: String,
        id: i64,
    },
    Read {
        folder: String,
        uid: String,
    },
    Save(Write),
    Trash {
        folder: String,
        uid: String,
        revision: i64,
    },
    Restore {
        generation: i64,
        folder: String,
        uid: String,
    },
    Purge {
        generation: i64,
        folder: String,
        uid: String,
    },
    Verify {
        folder: String,
        password: String,
    },
    Remove {
        folder: String,
        token: String,
        confirmation: String,
    },
}
fn opaque(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn envelope(input: &str, limit: usize) -> Result<()> {
    ensure!(
        input.len() <= limit && STANDARD.decode(input)?.len() >= 60,
        "invalid sealed value"
    );
    Ok(())
}
fn store<'a>(book: &Notebook, tx: &'a crate::storage::Session) -> Result<Store<'a>> {
    ensure!(book.access.is_none(), Denied);
    let (_, address) = book.authorize(tx, Permission::Admin)?;
    let store = Store {
        tx,
        ws: book.workspace_id,
        address,
    };
    ensure!(store.personal(book.actor)?, Denied);
    Ok(store)
}
pub fn linked(book: &Notebook, kind: &str, id: i64) -> Result<()> {
    let tx = book.connect()?.transaction()?;
    store(book, &tx)?.locate(kind, id)?;
    Ok(())
}
pub fn execute(book: &Notebook, session: &str, request: Request, verified: bool) -> Result<Value> {
    use Request::*;
    let db = book.connect()?;
    let tx = if matches!(
        request,
        Folders | Page { .. } | Read { .. } | Check { .. } | Locate { .. }
    ) {
        db.transaction()?
    } else {
        db.write()?
    };
    ensure!(
        accounts::session_owner(&tx, session)?.is_some_and(|(id, _, _)| id == book.actor),
        Denied
    );
    let repo = store(book, &tx)?;
    let value = match request {
        Folders => repo.folders()?,
        CreateFolder {
            folder,
            name,
            salt,
            wrapped,
        } => {
            ensure!(
                opaque(&folder)
                    && !name.trim().is_empty()
                    && name.len() <= 256
                    && !name.contains(['\n', '\r', '\0'])
                    && STANDARD.decode(&salt)?.len() == 16
                    && STANDARD.decode(&wrapped)?.len() == 92,
                "invalid folder"
            );
            repo.create(&folder, &salt, &wrapped, &name)?
        }
        Page {
            folder,
            cursor,
            scan,
            trash,
        } => {
            ensure!(!(scan && trash), Denied);
            let before = if let Some(token) = cursor {
                token
                    .strip_prefix(&format!("{folder}/"))
                    .ok_or(Denied)?
                    .parse::<i64>()?
            } else {
                i64::MAX
            };
            repo.page(&folder, before, scan, trash)?
        }
        Check { folder } => json!({"generation":repo.generation(&folder)?}),
        Locate { kind, id } => repo.locate(&kind, id)?,
        Read { folder, uid } => repo.read(&folder, &uid)?,
        Save(w) => {
            ensure!(
                opaque(&w.uid)
                    && w.title.len() <= 1024
                    && !w.title.contains(['\n', '\r', '\0'])
                    && (0..9007199254740991).contains(&w.revision),
                Denied
            );
            envelope(&w.payload, 8 * 1024 * 1024)?;
            ensure!(
                w.kind == "drawing"
                    || (w.kind == "note" && w.files.is_empty() && w.uploads.is_empty()),
                Denied
            );
            ensure!(
                w.files.len() <= 512
                    && w.uploads.len() <= w.files.len()
                    && w.files.iter().all(|id| opaque(id)),
                Denied
            );
            for f in &w.uploads {
                ensure!(w.files.contains(&f.id), Denied);
                envelope(&f.payload, 16 * 1024 * 1024)?;
            }
            repo.save(&w)?
        }
        Trash {
            folder,
            uid,
            revision,
        } => {
            repo.trash(&folder, &uid, revision)?;
            json!({})
        }
        Restore {
            folder,
            uid,
            generation,
        } => {
            ensure!(
                repo.generation(&folder)? == generation,
                crate::library::Conflict
            );
            repo.recover(&folder, &uid, false)?;
            json!({})
        }
        Purge {
            folder,
            uid,
            generation,
        } => {
            ensure!(
                repo.generation(&folder)? == generation,
                crate::library::Conflict
            );
            repo.recover(&folder, &uid, true)?;
            json!({})
        }
        Verify { folder, .. } => {
            ensure!(verified, Denied);
            let token = secret()?;
            repo.confirm(session, &folder, &hash(&token))?;
            json!({"token":token})
        }
        Remove {
            folder,
            token,
            confirmation,
        } => {
            repo.remove(session, &folder, &hash(&token), &confirmation)?;
            json!({})
        }
    };
    tx.commit()?;
    Ok(value)
}
