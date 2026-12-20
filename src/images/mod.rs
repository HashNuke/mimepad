use crate::library::policy::Permission;
mod repository;
use crate::notes::Notebook;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Cursor;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MCP_BODY_LIMIT: usize = MAX_BYTES.div_ceil(3) * 4 + 65536;
static DECODERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub fn metadata(repo: &Notebook, id: i64, mime: &str, size: usize) -> Value {
    json!({"attachment_id":id,"mime_type":mime,"size_bytes":size,"url":format!("{}/api/w/{}/attachments/{id}",repo.origin(),repo.workspace_id)})
}

pub fn upload(repo: &Notebook, bytes: Vec<u8>, declared: Option<&str>) -> Result<Value> {
    ensure!(bytes.len() <= MAX_BYTES, "image too large");
    let _permit = DECODERS.try_acquire().context("image service busy")?;
    let format = image::guess_format(&bytes).context("invalid image")?;
    let mime = match format {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::WebP => "image/webp",
        image::ImageFormat::Gif => "image/gif",
        _ => anyhow::bail!("unsupported image"),
    };
    ensure!(declared.is_none_or(|d| d == mime), "image type mismatch");
    let mut reader = image::ImageReader::with_format(Cursor::new(&bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| anyhow::anyhow!("invalid or oversized image"))?;
    // Do not expose a workspace-wide content match through the ID returned to a grant.
    let mut digest = Sha256::new();
    if repo
        .access
        .as_ref()
        .is_some_and(|a| a.connection_id.is_some())
    {
        digest.update(crate::issuer::secret()?.as_bytes());
    }
    digest.update(&bytes);
    let tx = repo.connect()?.write()?;
    repo.authorize(&tx, Permission::Edit)?;
    repo.upload_destination(&tx)?;
    let id = repository::store(&tx, repo, &digest.finalize(), mime, &bytes)?;
    repository::check_references(repo, &tx, &[id].into(), true)?;
    tx.commit()?;
    Ok(metadata(repo, id, mime, bytes.len()))
}

pub fn read(repo: &Notebook, id: i64) -> Result<(String, Vec<u8>)> {
    let tx = repo.connect()?.transaction()?;
    let (role, _) = repo.authorize(&tx, Permission::Read)?;
    if role == Permission::Read || repo.access.is_some() {
        repository::check_references(repo, &tx, &[id].into(), role >= Permission::Edit)?;
    }
    repository::fetch(&tx, repo.workspace_id, id)
}

pub async fn download(raw: &str) -> Result<Vec<u8>> {
    let url = crate::auth::endpoint(raw)?;
    let client = crate::issuer::public_https_client(&url).await?;
    let mut response = client.get(url).send().await?;
    ensure!(response.status().is_success(), "image request failed");
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(chunk.len() <= MAX_BYTES - bytes.len(), "image too large");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(crate) use repository::sweep;

pub fn new_note_refs(
    db: &crate::storage::Session,
    repo: &Notebook,
    id: i64,
    source: &str,
) -> Result<()> {
    let ids = references(source, repo.workspace_id, repo.origin());
    repository::check_references(repo, db, &ids, true)?;
    repository::add_note_refs(db, repo.workspace_id, id, &ids)
}

// Preserve even unresolved Markdown references as ordinary text. Only this
// owner's local attachment paths can establish a database association.
pub fn note_refs(
    db: &crate::storage::Session,
    user: i64,
    id: i64,
    source: &str,
    origin: &str,
    tool: Option<(&Notebook, &str)>,
) -> Result<()> {
    let mut ids = references(source, user, origin);
    if let Some((repo, previous)) = tool {
        let old = references(previous, user, origin);
        if !ids.is_disjoint(&old) {
            // Preserve unresolved Markdown as text instead of claiming later uploads.
            let attached = repository::attached(db, user, id)?;
            ids.retain(|id| !old.contains(id) || attached.contains(id));
        }
        repository::check_references(repo, db, &ids, true)?;
    }
    repository::note_refs(db, user, id, &ids)
}

fn references(source: &str, user: i64, origin: &str) -> std::collections::BTreeSet<i64> {
    use pulldown_cmark::{Event, Parser, Tag};
    let scoped = format!("/api/w/{user}/attachments/");
    Parser::new_ext(
        source,
        pulldown_cmark::Options::ENABLE_TABLES | pulldown_cmark::Options::ENABLE_FOOTNOTES,
    )
    .filter_map(|event| {
        let Event::Start(Tag::Image { dest_url, .. } | Tag::Link { dest_url, .. }) = event else {
            return None;
        };
        let path = dest_url.strip_prefix(origin).unwrap_or(&dest_url);
        let raw = path
            .strip_prefix("/api/attachments/")
            .or_else(|| path.strip_prefix(&scoped))?;
        let id = raw.parse::<i64>().ok()?;
        (id > 0 && raw == id.to_string()).then_some(id)
    })
    .collect()
}

pub fn drawing_refs(
    db: &crate::storage::Session,
    repo: &Notebook,
    id: i64,
    scene: &Value,
) -> Result<()> {
    let user = repo.workspace_id;
    let mut files = std::collections::BTreeMap::new();
    for el in scene["elements"].as_array().context("missing elements")? {
        if el["isDeleted"] == true || el["type"] != "image" {
            continue;
        }
        let file = el["fileId"].as_str().context("missing image file ID")?;
        let attachment = scene["attachments"][file]
            .as_i64()
            .context("missing image mapping")?;

        files.insert(file, attachment);
    }
    ensure!(
        scene
            .get("attachments")
            .is_none_or(|a| a.as_object().is_some_and(|m| m.len() == files.len())),
        "unused image mapping"
    );
    repository::check_references(repo, db, &files.values().copied().collect(), true)?;
    repository::drawing_refs(db, user, id, &files)
}
