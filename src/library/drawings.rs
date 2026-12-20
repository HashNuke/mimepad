use super::{Conflict, Kind, Store, Targets};
use crate::notes::{Notebook, validate_folder};
use anyhow::{Context, Result, ensure};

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

pub(super) fn redact_cards(
    targets: &Targets,
    scene: &mut Value,
    origin: Option<&str>,
) -> Result<()> {
    for el in scene["elements"]
        .as_array_mut()
        .context("missing elements")?
    {
        if let Some(origin) = origin
            && let Some(id) = targets.internal(origin, el["link"].as_str().unwrap_or_default())
            && !targets.active(id)
        {
            el["link"] = Value::Null;
            el["mimepadHiddenLink"] = json!(true);
        }
        if let Some(id) = el["customData"]["noteId"].as_i64()
            && !targets.active(id)
        {
            el["text"] = json!("");
            el["originalText"] = json!("");
            if el.get("rawText").is_some() {
                el["rawText"] = json!("");
            }
        }
    }
    Ok(())
}

pub fn read(repo: &Notebook, p: Read) -> Result<Value> {
    let (db, address) = repo.tool_read()?;
    let store = Store {
        tx: &db,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };

    let id = p.drawing_id;
    let (folder, title, revision, mut scene) = store.board(id)?;
    let targets = Targets::scene(&store, repo.origin(), &scene, !p.structured)?;
    redact_cards(&targets, &mut scene, p.structured.then_some(repo.origin()))?;
    let elements = scene["elements"]
        .as_array_mut()
        .context("missing elements")?;
    elements.retain(|el| el["isDeleted"] != true);
    for el in elements.iter_mut() {
        if let Some(target) = el["customData"]["noteId"].as_i64()
            && !targets.active(target)
        {
            el["customData"].as_object_mut().unwrap().remove("noteId");
            if !p.structured {
                el["text"] = Value::Null;
            }
        }
    }
    let mut result = json!({"drawing_id":id,"title":title,"folder":folder,"revision":revision,"url":format!("{address}/drawings/{id}")});
    if p.structured {
        let mut references = vec![];
        for el in elements {
            if let Some(note) =
                targets.internal(repo.origin(), el["link"].as_str().unwrap_or_default())
                && targets.active(note)
            {
                references.push(json!({"element_id":el["id"],"note_id":note,"url":super::linked_url(&address,note,el["link"].as_str().unwrap_or_default())}));
            }
        }
        result["references"] = json!(references);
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
            if let Some(note) =
                targets.internal(repo.origin(), el["link"].as_str().unwrap_or_default())
            {
                let is_card =
                    el["type"] == "text" && el["customData"]["noteId"].as_i64() == Some(note);
                let active = if is_card {
                    if let Some((title, content)) = targets.preview(note) {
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
                    targets.active(note)
                };
                if active {
                    item["note_id"] = json!(note);
                    item["url"] = json!(super::linked_url(
                        &address,
                        note,
                        el["link"].as_str().unwrap_or_default()
                    ));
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
    let (db, address) = repo.tool_read()?;
    let store = Store {
        tx: &db,
        actor: repo.actor,
        workspace: repo.workspace_id,
    };

    let term = p.query.trim().to_lowercase();
    let rows=store.board_titles()?.into_iter().filter(|(_,_,title)|title.to_lowercase().contains(&term)).map(|(id,folder,title)|json!({"drawing_id":id,"title":title,"folder":folder,"url":format!("{address}/drawings/{id}")})).collect::<Vec<_>>();
    Ok(json!({"drawings":rows}))
}

type Links = std::collections::HashMap<String, (String, Option<i64>)>;

pub(super) fn links(scene: &Value) -> Result<Links> {
    Ok(scene["elements"]
        .as_array()
        .context("missing elements")?
        .iter()
        .filter(|e| e["isDeleted"] != true)
        .filter_map(|e| {
            Some((
                e["id"].as_str()?.to_owned(),
                (
                    e["link"].as_str()?.to_owned(),
                    e["customData"]["noteId"].as_i64(),
                ),
            ))
        })
        .collect())
}

pub(super) fn write(
    repo: &Notebook,
    store: &Store<'_>,
    id: i64,
    revision: i64,
    mut scene: Value,
    previous: Links,
    address: &str,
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
    let changed = elements
        .iter()
        .filter(|el| el["isDeleted"] != true)
        .filter_map(|el| {
            let old = previous.get(el["id"].as_str()?).map(|pair| pair.0.as_str());
            let new = el["link"].as_str();
            if old == new {
                return None;
            }
            Some((new.or(old)?, None))
        });
    let targets = Targets::load(store, repo.origin(), changed, false)?;
    // A redacted scene must round-trip while a linked note is recoverable.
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
        let original = el["id"].as_str().and_then(|k| previous.get(k));
        let prior = original.map(|(link, _)| link.as_str());
        let hidden = el
            .as_object_mut()
            .and_then(|object| object.remove("mimepadHiddenLink"))
            == Some(json!(true));
        if el["link"].is_null()
            && let Some(link) = prior
            && let Some(target) = targets.internal(repo.origin(), link)
            && (hidden || !targets.active(target))
        {
            el["link"] = json!(link);
            if hidden
                && original.is_some_and(|(_, note)| *note == Some(target))
                && let Some(data) = el["customData"].as_object_mut()
            {
                data.insert("noteId".into(), json!(target));
            }
        }
        let link = el["link"].as_str();
        if link != prior
            && let Some(target) = targets.internal(repo.origin(), link.unwrap_or_default())
        {
            ensure!(targets.active(target), "note unavailable");
        }
    }
    let body = serde_json::to_string(&scene)?;
    ensure!(body.len() <= 16 * 1024 * 1024, "scene too large");
    let new = store
        .save(Kind::Drawing, id, revision, &body, "")?
        .ok_or(Conflict)?;
    crate::images::drawing_refs(store.tx, repo, id, &scene)?;

    Ok(json!({"drawing_id":id,"revision":new,"url":format!("{address}/drawings/{id}")}))
}

pub fn create(repo: &Notebook, p: Create) -> Result<Value> {
    validate_folder(&p.folder)?;
    ensure!(!p.title.trim().is_empty(), "missing title");
    repo.mutate(super::Permission::Edit, |store, address| {
        repo.allow_destination(store.tx, &p.folder)?;
        store.insert_folder(&p.folder)?;
        let id = store.insert_drawing(&p.folder, &p.title)?;
        write(
            repo,
            &store,
            id,
            1,
            p.scene.unwrap_or_else(|| json!({"elements":[]})),
            Links::new(),
            address,
        )
    })
}

pub fn edit(repo: &Notebook, p: Edit) -> Result<Value> {
    repo.mutate(super::Permission::Edit, |store, address| {
        let (_, _, revision, mut scene) = store.board(p.drawing_id)?;
        if revision != p.revision {
            return Err(Conflict.into());
        }
        let previous = links(&scene)?;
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
        write(
            repo,
            &store,
            p.drawing_id,
            revision,
            scene,
            previous,
            address,
        )
    })
}
