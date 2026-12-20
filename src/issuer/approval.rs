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

pub(super) fn workspaces(db: &Connection, user: i64) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT w.id,CASE WHEN w.personal_owner IS NULL THEN w.name || ' (' || w.slug || ')' ELSE w.name END,m.role,
      (SELECT json_group_array(json_object('id',identity,'name',name) ORDER BY name,identity) FROM folders WHERE workspace_id=w.id)
      FROM memberships m JOIN workspaces w ON w.id=m.workspace_id
      WHERE m.user_id=? ORDER BY w.personal_owner IS NULL,w.name,w.id")?;
    let mut rows = stmt.query([user])?;
    let mut result = vec![];
    while let Some(row) = rows.next()? {
        let folders: Value = serde_json::from_str(&row.get::<_, String>(3)?)?;
        result.push(json!({"id":row.get::<_,i64>(0)?,"name":row.get::<_,String>(1)?,"role":row.get::<_,String>(2)?,"folders":folders}));
    }
    Ok(result)
}
pub(super) enum Outcome {
    Granted(String),
    Changed(Box<Review>, Vec<Value>),
    Expired,
    Invalid,
}
pub(super) fn issue(
    db: &mut Connection,
    mut r: Review,
    choice: Value,
    logo: Option<Vec<u8>>,
) -> Result<Outcome> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let encoded: Option<String> = tx
        .query_row(
            "SELECT password_hash FROM users WHERE id=?",
            [r.user],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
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
    tx.execute(
        "DELETE FROM oauth_grants WHERE code_exp<=unixepoch() AND NOT EXISTS(
        SELECT 1 FROM oauth_tokens WHERE grant_id=oauth_grants.id AND expires>unixepoch())",
        [],
    )?;
    tx.execute("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,scope,code_exp,access_mode,logo)
        VALUES(?,?,?,?,?,?,'notes',unixepoch()+300,?,?)", params![r.user,q.client_id,q.resource,q.redirect_uri,q.code_challenge,hash(&code),if selection.is_some(){"selected"}else{"all"},logo])?;
    let grant = tx.last_insert_rowid();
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
            tx.execute(
                "INSERT INTO grant_workspaces(grant_id,workspace_id,all_folders) VALUES(?,?,?)",
                params![grant, id, all],
            )?;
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
            for item in ids {
                let Some(identity) = item.as_str() else {
                    return Ok(Outcome::Invalid);
                };
                if !available.remove(identity) {
                    return Ok(Outcome::Invalid);
                }
                tx.execute(
                    "INSERT INTO grant_folders(grant_id,workspace_id,identity) VALUES(?,?,?)",
                    params![grant, id, identity],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(Outcome::Granted(code))
}
