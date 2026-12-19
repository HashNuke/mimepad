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
    json!({"attachment_id":id,"mime_type":mime,"size_bytes":size,"url":format!("{}/api/attachments/{id}",repo.origin())})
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
    let id = repository::store(repo, &Sha256::digest(&bytes), mime, &bytes)?;
    Ok(metadata(repo, id, mime, bytes.len()))
}

pub fn read(repo: &Notebook, id: i64) -> Result<(String, Vec<u8>)> {
    repository::fetch(repo, id)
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
