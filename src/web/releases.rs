use super::version;
use crate::notes::Repository;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

impl Release {
    fn published(self) -> Option<String> {
        (!self.draft && !self.prerelease && version::stable(&self.tag_name))
            .then_some(self.tag_name)
    }
}

pub(super) fn display(current: &str, tag: Option<&str>) -> Value {
    let mut result = json!({"current":current});
    if let Some(tag) = tag.filter(|t| version::newer(current, t)) {
        result["available"] = json!({"version":&tag[1..],"changelog":format!("https://github.com/HashNuke/mimepad/releases/tag/{tag}")});
    }
    result
}

async fn fetch(endpoint: &str) -> anyhow::Result<Release> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("MimePad")
        .build()?
        .get(endpoint)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

async fn check(repo: Repository, now: i64, endpoint: &str) -> anyhow::Result<bool> {
    let db = repo.clone();
    if !tokio::task::spawn_blocking(move || db.claim_check(now)).await?? {
        return Ok(false);
    }
    if let Some(tag) = fetch(endpoint).await.ok().and_then(Release::published) {
        tokio::task::spawn_blocking(move || repo.store_release(now, &tag)).await??;
    }
    Ok(true)
}

pub(crate) async fn maintain(repo: Repository) {
    loop {
        let now = jiff::Timestamp::now().as_second();
        let _ = check(
            repo.clone(),
            now,
            "https://api.github.com/repos/HashNuke/mimepad/releases/latest",
        )
        .await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn installation_cache() -> anyhow::Result<()> {
        std::fs::create_dir_all("tmp")?;
        let dir = tempfile::tempdir_in("tmp")?;
        let url = url::Url::parse("https://notes.example/mcp")?;
        let repo = Repository::open(dir.path(), &url).await?.0;
        let server = axum::Router::new()
            .route("/ok",axum::routing::get(||async {axum::Json(json!({"tag_name":"v1.10.0","draft":false,"prerelease":false,"html_url":"https://invalid.example"}))}))
            .route("/limit",axum::routing::get(||async {axum::http::StatusCode::TOO_MANY_REQUESTS}));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let task = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
        let ok = format!("{base}/ok");
        let (a, b) = tokio::join!(check(repo.clone(), 1, &ok), check(repo.clone(), 1, &ok));
        assert_ne!(a?, b?);
        assert!(!check(repo.clone(), 0, &ok).await?);
        drop(repo);
        let repo = Repository::open(dir.path(), &url).await?.0;
        assert!(!check(repo.clone(), 86400, &ok).await?);
        assert!(check(repo.clone(), 86401, &format!("{base}/limit")).await?);
        assert!(!check(repo.clone(), 86402, &ok).await?);
        task.abort();
        assert!(check(repo.clone(), 172801, &ok).await?);
        let tag = repo.latest_release()?;
        assert_eq!(
            display("1.9.0", tag.as_deref()),
            json!({"current":"1.9.0","available":{"version":"1.10.0","changelog":"https://github.com/HashNuke/mimepad/releases/tag/v1.10.0"}})
        );
        assert_eq!(
            display("1.10.0", tag.as_deref()),
            json!({"current":"1.10.0"})
        );
        Ok(())
    }

    #[test]
    fn ignore_unpublished() {
        for (draft, prerelease, tag) in [
            (true, false, "v2.0.0"),
            (false, true, "v2.0.0"),
            (false, false, "v2.0"),
        ] {
            assert!(
                Release {
                    draft,
                    prerelease,
                    tag_name: tag.into()
                }
                .published()
                .is_none()
            );
        }
    }
}
