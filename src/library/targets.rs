use super::Store;
use anyhow::Result;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

// Resolve only this document's references, inside its authorized transaction.
pub(super) struct Targets {
    slugs: HashSet<String>,
    notes: HashMap<i64, (String, String)>,
}

impl Targets {
    pub fn scene(store: &Store<'_>, origin: &str, scene: &Value, previews: bool) -> Result<Self> {
        Self::load(
            store,
            origin,
            scene["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|el| {
                    (
                        el["link"].as_str().unwrap_or_default(),
                        el["customData"]["noteId"].as_i64(),
                    )
                }),
            previews,
        )
    }

    pub fn load<'a>(
        store: &Store<'_>,
        origin: &str,
        links: impl IntoIterator<Item = (&'a str, Option<i64>)>,
        previews: bool,
    ) -> Result<Self> {
        let mut ids = HashSet::new();
        let mut scoped = HashSet::new();
        let mut requested = HashSet::new();
        for (raw, card) in links {
            ids.extend(card);
            match parse(origin, raw) {
                Some((Some(slug), id)) => {
                    requested.insert(slug);
                    scoped.insert((slug, id));
                }
                Some((None, id)) => {
                    ids.insert(id);
                }
                None => {}
            }
        }
        let slugs = if requested.is_empty() {
            HashSet::new()
        } else {
            store.slugs(&requested)?
        };
        ids.extend(
            scoped
                .into_iter()
                .filter_map(|(slug, id)| slugs.contains(slug).then_some(id)),
        );
        let notes = if ids.is_empty() {
            HashMap::new()
        } else {
            store.linked_notes(&ids, previews)?
        };
        Ok(Self { slugs, notes })
    }
    pub fn internal(&self, origin: &str, raw: &str) -> Option<i64> {
        let (slug, id) = parse(origin, raw)?;
        slug.is_none_or(|s| self.slugs.contains(s)).then_some(id)
    }
    pub fn active(&self, id: i64) -> bool {
        self.notes.contains_key(&id)
    }
    pub fn preview(&self, id: i64) -> Option<(String, String)> {
        self.notes.get(&id).cloned()
    }
}

fn parse<'a>(origin: &str, raw: &'a str) -> Option<(Option<&'a str>, i64)> {
    let path = raw
        .strip_prefix(origin)
        .unwrap_or(raw)
        .split(['?', '#'])
        .next()?;
    let (slug, id) = if let Some(id) = path.strip_prefix("/notes/") {
        (None, id)
    } else {
        let (slug, id) = path.strip_prefix("/w/")?.split_once("/notes/")?;
        (Some(slug), id)
    };
    let n = id.parse::<i64>().ok()?;
    (n > 0 && n.to_string() == id).then_some((slug, n))
}
