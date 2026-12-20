pub(crate) use repository::valid_username;
mod repository;
#[cfg(test)]
mod tests;

use crate::notes::Repository;
use anyhow::{Result, ensure};
use repository::Store;
use serde::Deserialize;
use serde_json::{Value, json};

pub struct Spaces<'a>(pub &'a Repository, pub i64);

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Create { value: String },
    General { name: String, slug: String },
    Switch,
    Invite { value: String, role: String },
    Link { role: String },
    Revoke { value: String },
    Role { value: String, role: String },
    Remove { value: String },
    Leave,
    Accept { value: String },
    Decline { value: String },
}

fn name(raw: &str) -> Result<&str> {
    let n = raw.trim();
    ensure!(
        (1..=80).contains(&n.chars().count())
            && !n.contains('\0')
            && !n.replace('ſ', "s").eq_ignore_ascii_case("personal"),
        "invalid name"
    );
    Ok(n)
}

fn slug(n: &str) -> String {
    let mut result = n
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    result.truncate(63);
    if result.is_empty() {
        "workspace".into()
    } else {
        result.trim_end_matches('-').into()
    }
}

impl Spaces<'_> {
    pub fn apply(&self, id: i64, action: Action) -> Result<Value> {
        use Action::*;
        let mut db = self.0.connect()?;
        if matches!(action, Create { .. } | General { .. }) {
            repository::limit(&mut db, self.1)?;
        }
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let store = Store(&tx, self.1, id);
        let result = match action {
            Create { value } => {
                let n = name(&value)?;
                let base = slug(n);
                let mut candidate = base.clone();
                let mut i = 2;
                while !store.available(&candidate)? {
                    let suffix = format!("-{i}");
                    candidate = format!(
                        "{}{}",
                        base[..base.len().min(63 - suffix.len())].trim_end_matches('-'),
                        suffix
                    );
                    i += 1;
                }
                let created = store.create(n, &candidate)?;
                json!({"id":created,"slug":candidate})
            }
            Accept { value } => store.respond(&value, true)?,
            Decline { value } => store.respond(&value, false)?,
            other => {
                let (role, personal) = store.access()?;
                match other {
                    Switch => store.remember()?,
                    General { name: raw, slug } => {
                        ensure!(role == "admin");
                        let n = if personal {
                            ensure!(raw == "Personal");
                            "Personal"
                        } else {
                            name(&raw)?
                        };
                        let address = slug.trim().to_ascii_lowercase();
                        ensure!(!address.contains('\0'));
                        store.update(n, &address)?;
                    }
                    Leave => {
                        ensure!(!personal);
                        store.leave()?;
                    }
                    action => {
                        ensure!(role == "admin" && !personal);
                        match action {
                            Invite { value, role } => {
                                let token = store.invite(Some(&value), &role)?;
                                tx.commit()?;
                                return Ok(json!({"token":token}));
                            }
                            Link { role } => {
                                let token = store.invite(None, &role)?;
                                tx.commit()?;
                                return Ok(json!({"token":token}));
                            }
                            Revoke { value } => store.revoke(&value)?,
                            Role { value, role } => store.member(&value, Some(&role))?,
                            Remove { value } => store.member(&value, None)?,
                            _ => unreachable!(),
                        }
                    }
                }
                json!({})
            }
        };
        tx.commit()?;
        Ok(result)
    }
    pub fn details(&self, id: i64) -> Result<Value> {
        let mut db = self.0.connect()?;
        let tx = db.transaction()?;
        let store = Store(&tx, self.1, id);
        let (role, personal) = store.access()?;
        store.details(role == "admin" && !personal)
    }
}

impl Spaces<'_> {
    pub fn list(&self) -> Result<Value> {
        let mut db = self.0.connect()?;
        let tx = db.transaction()?;
        Store(&tx, self.1, 0).list()
    }
}
pub fn preview(repo: &Repository, token: &str) -> Result<Value> {
    repository::preview(&repo.connect()?, token)
}
pub fn eligible(repo: &Repository, token: &str, username: &str) -> Result<()> {
    ensure!(repository::valid_username(username));
    repository::eligible(&repo.connect()?, token, username)
}
pub fn register(repo: &Repository, token: &str, username: &str, encoded: &str) -> Result<String> {
    let session = crate::issuer::secret()?;
    ensure!(repository::valid_username(username));
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    repository::enroll(
        &tx,
        token,
        username,
        encoded,
        &crate::issuer::hash(&session),
    )?;
    tx.commit()?;
    Ok(session)
}

pub(crate) fn access(db: &rusqlite::Connection, actor: i64, workspace: i64) -> Result<String> {
    Ok(Store(db, actor, workspace).access()?.0)
}
