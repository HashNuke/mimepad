pub(crate) use repository::Workspace;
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

pub fn valid_username(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn invite(store: &Store<'_>, username: Option<&str>, role: &str) -> Result<String> {
    if let Some(name) = username {
        ensure!(valid_username(name));
    }
    let token = crate::issuer::secret()?;
    store.insert_invite(&token, username, role)?;
    Ok(token)
}

fn respond(store: &Store<'_>, token: &str, accept: bool) -> Result<Value> {
    let invite = store.take_invite(token)?;
    if accept {
        store.join(&invite)?;
    }
    Ok(json!({"id":invite.workspace_id}))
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
        let db = self.0.connect()?;
        if matches!(action, Create { .. } | General { .. }) {
            // A rejected slug still counts towards the rate limit.
            let attempt = db.write()?;
            repository::limit(&attempt, self.1)?;
            attempt.commit()?;
        }
        let tx = db.write()?;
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
            Accept { value } => respond(&store, &value, true)?,
            Decline { value } => respond(&store, &value, false)?,
            other => {
                let (role, personal, _) = store.access()?;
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
                                let token = invite(&store, Some(&value), &role)?;
                                tx.commit()?;
                                return Ok(json!({"token":token}));
                            }
                            Link { role } => {
                                let token = invite(&store, None, &role)?;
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
        let db = self.0.connect()?;
        let tx = db.transaction()?;
        let store = Store(&tx, self.1, id);
        let (role, personal, _) = store.access()?;
        store.details(role == "admin" && !personal)
    }
}

impl Spaces<'_> {
    pub fn list(&self) -> Result<Value> {
        let db = self.0.connect()?;
        let tx = db.transaction()?;
        Store(&tx, self.1, 0).list()
    }
}
pub fn preview(repo: &Repository, token: &str) -> Result<Value> {
    repository::preview(&repo.connect()?, token)
}
pub fn eligible(repo: &Repository, token: &str, username: &str) -> Result<()> {
    ensure!(valid_username(username));
    repository::eligible(&repo.connect()?, token, username)
}
pub fn register(repo: &Repository, token: &str, username: &str, encoded: &str) -> Result<String> {
    let session = crate::issuer::secret()?;
    ensure!(valid_username(username));
    let db = repo.connect()?;
    let tx = db.write()?;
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

pub(crate) fn access(
    db: &crate::storage::Session,
    actor: i64,
    workspace: i64,
) -> Result<(String, String)> {
    let (role, _, slug) = Store(db, actor, workspace).access()?;
    Ok((role, slug))
}
