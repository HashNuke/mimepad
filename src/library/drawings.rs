use super::{Conflict, Kind, Store};
use crate::notes::{Notebook, validate_folder};
use anyhow::{Context, Result, ensure};
use rusqlite::TransactionBehavior;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    pub folder: String,
    pub title: String,
    /// Native Excalidraw elements, optional appState and attachments mapping fileId to attachment_id.
    pub scene: Option<Value>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub drawing_id: i64,
    #[serde(default)]
    pub structured: bool,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub drawing_id: i64,
    pub revision: i64,
    /// Complete replacement elements keyed by their native id. Other elements retain their order.
    #[serde(default)]
    pub upsert: Vec<Value>,
    #[serde(default)]
    pub remove: Vec<String>,
    #[serde(default)]
    pub attachments: BTreeMap<String, i64>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub query: String,
}

pub fn validate(scene: &Value) -> Result<()> {
    ensure!(scene.get("files").is_none(), "upload images separately");
    let mut ids = HashSet::new();
    for el in scene["elements"].as_array().context("missing elements")? {
        let id = el["id"].as_str().context("missing element ID")?;
        ensure!(
            !id.is_empty() && ids.insert(id),
            "invalid or duplicate element ID"
        );
        ensure!(
            matches!(
                el["type"].as_str(),
                Some(
                    "text"
                        | "arrow"
                        | "line"
                        | "freedraw"
                        | "rectangle"
                        | "ellipse"
                        | "diamond"
                        | "image"
                        | "frame"
                        | "magicframe"
                        | "embeddable"
                        | "iframe"
                )
            ),
            "invalid element type"
        );
    }
    Ok(())
}

fn url(repo: &Notebook, id: i64) -> String {
    format!("{}/drawings/{id}", repo.origin())
}

pub fn read(repo: &Notebook, p: Read) -> Result<Value> {
    let db = repo.connect()?;
    let store = Store {
        tx: &db,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };
    let id = p.drawing_id;
    let (folder, title, revision, mut scene) = store.board(id)?;
    let elements = scene["elements"]
        .as_array_mut()
        .context("missing elements")?;
    elements.retain(|el| el["isDeleted"] != true);
    let mut result = json!({"drawing_id":id,"title":title,"folder":folder,"revision":revision,"url":url(repo,id)});
    if p.structured {
        result["scene"] = scene;
    } else {
        let mut compact = Vec::new();
        for el in scene["elements"].as_array().unwrap() {
            let mut item = json!({"id":el["id"],"type":el["type"]});
            for field in [
                "text",
                "groupIds",
                "containerId",
                "link",
                "customData",
                "boundElements",
                "frameId",
            ] {
                if let Some(value) = el.get(field) {
                    item[field] = value.clone();
                }
            }
            if el["type"] == "arrow" {
                item["from"] = el["startBinding"]["elementId"].clone();
                item["to"] = el["endBinding"]["elementId"].clone();
            }
            if let Some(file) = el["fileId"].as_str() {
                item["attachment_id"] = scene["attachments"][file].clone();
            }
            if let Some(note) = el["link"]
                .as_str()
                .and_then(|v| v.strip_prefix("/notes/"))
                .and_then(|v| v.parse::<i64>().ok())
            {
                let is_card =
                    el["type"] == "text" && el["customData"]["noteId"].as_i64() == Some(note);
                let active = if is_card {
                    if let Some((title, content)) = store.card_preview(note)? {
                        let excerpt = content
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(60)
                            .collect::<String>();
                        item["text"] = json!(
                            [title, excerpt]
                                .into_iter()
                                .filter(|v| !v.is_empty())
                                .collect::<Vec<_>>()
                                .join("\n")
                        );
                        true
                    } else {
                        item["text"] = Value::Null;
                        false
                    }
                } else {
                    store.active_note(note)?
                };
                if active {
                    item["note_id"] = json!(note);
                } else {
                    item["link"] = Value::Null;
                    item["unavailable"] = json!(true);
                }
            }
            compact.push(item);
        }
        result["elements"] = Value::Array(compact);
    }
    Ok(result)
}

pub fn search(repo: &Notebook, p: Search) -> Result<Value> {
    let db = repo.connect()?;
    let store = Store {
        tx: &db,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };
    let term = p.query.trim().to_lowercase();
    let rows=store.board_titles()?.into_iter().filter(|(_,_,title)|title.to_lowercase().contains(&term)).map(|(id,folder,title)|json!({"drawing_id":id,"title":title,"folder":folder,"url":url(repo,id)})).collect::<Vec<_>>();
    Ok(json!({"drawings":rows}))
}

pub(super) fn write(
    repo: &Notebook,
    store: &Store<'_>,
    id: i64,
    revision: i64,
    mut scene: Value,
) -> Result<Value> {
    validate(&scene)?;
    let elements = scene["elements"]
        .as_array_mut()
        .context("missing elements")?;
    let ids: HashSet<String> = elements
        .iter()
        .filter(|e| e["isDeleted"] != true)
        .filter_map(|e| e["id"].as_str().map(str::to_owned))
        .collect();
    let mut previous = None;
    for el in elements {
        if el["isDeleted"] == true {
            continue;
        }
        for key in ["startBinding", "endBinding"] {
            if el[key]["elementId"]
                .as_str()
                .is_some_and(|id| !ids.contains(id))
            {
                el[key] = Value::Null;
            }
        }
        for key in ["frameId", "containerId"] {
            if el[key].as_str().is_some_and(|id| !ids.contains(id)) {
                el[key] = Value::Null;
            }
        }
        if let Some(bound) = el.get_mut("boundElements").and_then(Value::as_array_mut) {
            bound.retain(|b| b["id"].as_str().is_some_and(|id| ids.contains(id)));
        }
        if let Some(raw) = el["link"].as_str().and_then(|v| v.strip_prefix("/notes/")) {
            let target = raw.parse::<i64>()?;
            if !store.active_note(target)? {
                // An old card may outlive its target. Never resolve it to another account.
                if previous.is_none() {
                    previous = Some(store.board(id)?.3);
                }
                ensure!(
                    previous
                        .as_ref()
                        .and_then(|s| s["elements"].as_array())
                        .is_some_and(|old| old.iter().any(|e| e["isDeleted"] != true
                            && e["id"] == el["id"]
                            && e["link"] == el["link"])),
                    "note unavailable"
                );
            }
        }
    }
    let body = serde_json::to_string(&scene)?;
    ensure!(body.len() <= 16 * 1024 * 1024, "scene too large");
    let new = store
        .save(Kind::Drawing, id, revision, &body, "")?
        .ok_or(Conflict)?;
    crate::images::drawing_refs(store.tx, store.workspace, id, &scene)?;
    Ok(json!({"drawing_id":id,"revision":new,"url":url(repo,id)}))
}

pub fn create(repo: &Notebook, p: Create) -> Result<Value> {
    validate_folder(&p.folder)?;
    ensure!(!p.title.trim().is_empty(), "missing title");
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let store = Store {
        tx: &tx,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };
    store.folder(&p.folder, true)?;
    let id = store.create(Kind::Drawing, &p.folder, &p.title, false)?;
    let result = write(
        repo,
        &store,
        id,
        1,
        p.scene.unwrap_or_else(|| json!({"elements":[]})),
    )?;
    tx.commit()?;
    Ok(result)
}

pub fn edit(repo: &Notebook, p: Edit) -> Result<Value> {
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let store = Store {
        tx: &tx,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };
    let (_, _, revision, mut scene) = store.board(p.drawing_id)?;
    if revision != p.revision {
        return Err(Conflict.into());
    }
    let elements = scene["elements"]
        .as_array_mut()
        .context("missing elements")?;
    let remove = p.remove.into_iter().collect::<HashSet<_>>();
    elements.retain(|e| !e["id"].as_str().is_some_and(|id| remove.contains(id)));
    let mut positions = elements
        .iter()
        .enumerate()
        .map(|(i, e)| (e["id"].as_str().unwrap_or_default().to_owned(), i))
        .collect::<BTreeMap<_, _>>();
    for element in p.upsert {
        let id = element["id"].as_str().context("missing element id")?;
        ensure!(!remove.contains(id), "ambiguous edit");
        if let Some(pos) = positions.remove(id) {
            elements[pos] = element
        } else {
            elements.push(element)
        }
    }
    let files = elements
        .iter()
        .filter(|e| e["isDeleted"] != true && e["type"] == "image")
        .filter_map(|e| e["fileId"].as_str().map(str::to_owned))
        .collect::<HashSet<_>>();
    for (file, id) in p.attachments {
        scene["attachments"][file] = json!(id);
    }
    if let Some(map) = scene.get_mut("attachments").and_then(Value::as_object_mut) {
        map.retain(|k, _| files.contains(k));
    }
    let result = write(repo, &store, p.drawing_id, revision, scene)?;
    tx.commit()?;
    Ok(result)
}
