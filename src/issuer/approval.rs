use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
    time::Instant,
};

#[derive(Clone, Default)]
pub(super) struct Reviews(Arc<Mutex<HashMap<String, Review>>>);
pub(super) struct Review {
    pub request: Request,
    pub user: i64,
    pub username: String,
    pub credential: String,
    pub snapshot: String,
    pub started: Instant,
}
impl Reviews {
    pub fn insert(&self, key: String, review: Review) -> bool {
        let mut pending = self.0.lock().unwrap();
        pending.retain(|_, r| r.started.elapsed() < Duration::from_secs(300));
        if pending.len() >= 256 {
            return false;
        }
        pending.insert(hash(&key), review);
        true
    }
    pub fn consume(&self, key: &str, q: &Request) -> Option<Review> {
        self.0
            .lock()
            .unwrap()
            .remove(&hash(key))
            .filter(|r| r.started.elapsed() < Duration::from_secs(300) && r.request == *q)
    }
}

pub(super) use super::repository::workspaces;
pub(super) enum Outcome {
    Granted(String),
    Changed(Box<Review>, Vec<Value>),
    Expired,
    Invalid,
}
pub(super) fn issue(
    db: &mut Session,
    mut r: Review,
    choice: Value,
    logo: Option<Vec<u8>>,
) -> Result<Outcome> {
    let tx = db.write()?;
    let encoded = crate::accounts::credential(&tx, r.user)?;
    let spaces = workspaces(&tx, r.user)?;
    if encoded.as_deref().map(hash).as_ref() != Some(&r.credential)
        || r.started.elapsed() >= Duration::from_secs(300)
    {
        return Ok(Outcome::Expired);
    }
    let snapshot = hash(&serde_json::to_string(&spaces)?);
    if snapshot != r.snapshot {
        r.snapshot = snapshot;
        return Ok(Outcome::Changed(Box::new(r), spaces));
    }
    let Some(fields) = choice.as_object() else {
        return Ok(Outcome::Invalid);
    };
    let selection = match choice["future"].as_bool() {
        Some(true) if fields.len() == 1 => None,
        Some(false) if fields.len() == 2 => match choice["selection"].as_object() {
            Some(map) if !map.is_empty() => Some(map),
            _ => return Ok(Outcome::Invalid),
        },
        _ => return Ok(Outcome::Invalid),
    };
    let code = secret()?;
    let q = r.request;
    repository::expire_grants(&tx)?;
    let grant = repository::issue(
        &tx,
        r.user,
        &q,
        &hash(&code),
        if selection.is_some() {
            "selected"
        } else {
            "all"
        },
        logo,
    )?;
    if let Some(selected) = selection {
        for (key, folders) in selected {
            let Ok(id) = key.parse::<i64>() else {
                return Ok(Outcome::Invalid);
            };
            if id <= 0 || key.starts_with(['0', '+']) {
                return Ok(Outcome::Invalid);
            }
            let Some(space) = spaces.iter().find(|w| w["id"] == id) else {
                return Ok(Outcome::Invalid);
            };
            let all = folders == "all";
            repository::grant_workspace(&tx, grant, id, all)?;
            if all {
                continue;
            }
            let Some(ids) = folders.as_array().filter(|v| !v.is_empty()) else {
                return Ok(Outcome::Invalid);
            };
            let mut available = space["folders"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|f| f["id"].as_str())
                .collect::<HashSet<_>>();
            let mut selected_ids = Vec::new();
            for item in ids {
                let Some(identity) = item.as_str() else {
                    return Ok(Outcome::Invalid);
                };
                if !available.remove(identity) {
                    return Ok(Outcome::Invalid);
                }
                selected_ids.push(identity);
            }
            repository::grant_folders(&tx, grant, id, &selected_ids)?;
        }
    }
    tx.commit()?;
    Ok(Outcome::Granted(code))
}
