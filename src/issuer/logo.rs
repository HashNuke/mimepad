use super::*;
use image::{ImageFormat, ImageReader};
use std::io::Cursor;
pub(super) async fn load(uri: Option<String>) -> Option<Vec<u8>> {
    tokio::time::timeout(Duration::from_secs(2), fetch(uri?))
        .await
        .ok()?
        .ok()
}
async fn fetch(uri: String) -> Result<Vec<u8>> {
    let url = Url::parse(&uri)?;
    let mut res = public_https_client(&url).await?.get(url).send().await?;
    ensure!(res.status().is_success(), "missing logo");
    let format = match res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
    {
        Some("image/png") => ImageFormat::Png,
        Some("image/jpeg") => ImageFormat::Jpeg,
        Some("image/webp") => ImageFormat::WebP,
        _ => anyhow::bail!("unsupported logo"),
    };
    let mut data = vec![];
    while let Some(chunk) = res.chunk().await? {
        ensure!(data.len() + chunk.len() <= 256 * 1024, "oversized logo");
        data.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || thumbnail(data, format)).await?
}
fn thumbnail(data: Vec<u8>, format: ImageFormat) -> Result<Vec<u8>> {
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let mut png = Cursor::new(Vec::new());
    reader
        .decode()?
        .thumbnail(56, 56)
        .write_to(&mut png, ImageFormat::Png)?;
    Ok(png.into_inner())
}
