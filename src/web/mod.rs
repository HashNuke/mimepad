mod assets;
pub(crate) mod releases;
mod repository;
mod service;
mod spaces;
mod version;

use crate::{issuer::hash, notes::Repository};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use service::Sessions;
use std::sync::Arc;

#[derive(Clone)]
struct Web {
    sessions: Sessions,
    origin: String,
    host: String,
    secure: bool,
}

type Http<T> = Result<T, StatusCode>;

pub fn router(repo: Arc<Repository>, resource: &url::Url, enabled: bool) -> Router {
    let web = Web {
        sessions: Sessions::new(repo, enabled),
        origin: resource.origin().ascii_serialization(),
        host: resource[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),
        secure: resource.scheme() == "https",
    };
    Router::new()
        .route("/api/session", get(profile).post(login).delete(logout))
        .route("/api/workspaces", get(spaces::list))
        .route(
            "/api/workspaces/{id}",
            get(spaces::details).post(spaces::apply),
        )
        .route("/api/invitation", axum::routing::post(spaces::preview))
        .route("/api/register", axum::routing::post(spaces::register))
        .layer(DefaultBodyLimit::max(16384))
        .route(
            "/api/library",
            get(library)
                .post(change)
                .layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .route(
            "/api/attachments",
            axum::routing::post(upload)
                .layer(DefaultBodyLimit::max(crate::images::MAX_BYTES + 65536)),
        )
        .route("/api/attachments/{id}", get(image))
        .layer(middleware::from_fn_with_state(web.clone(), protect))
        .with_state(web)
        .merge(assets::routes())
}

async fn protect(State(web): State<Web>, req: Request, next: Next) -> Http<Response> {
    let headers = req.headers();
    if headers.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(web.host.as_str())
        || (req.method() != "GET"
            && headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
                != Some(web.origin.as_str()))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    Ok(response)
}

impl Web {
    fn cookie_name(&self) -> &'static str {
        if self.secure {
            "__Host-mimepad"
        } else {
            "mimepad"
        }
    }
    fn cookie(&self, token: &str, age: u32) -> String {
        format!(
            "{}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={age}{}",
            self.cookie_name(),
            if self.secure { "; Secure" } else { "" }
        )
    }
    fn digest(&self, h: &HeaderMap) -> Http<String> {
        h.get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|s| s.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .find(|(k, _)| *k == self.cookie_name())
            .map(|(_, value)| hash(value))
            .filter(|digest| {
                h.get("x-mimepad-session")
                    .is_none_or(|tag| tag.as_bytes() == hash(digest).as_bytes())
            })
            .ok_or(StatusCode::UNAUTHORIZED)
    }
    async fn user(&self, h: &HeaderMap) -> Http<(i64, String, Option<String>)> {
        let digest = self.digest(h)?;
        let sessions = self.sessions.clone();
        blocking(move || sessions.current(&digest))
            .await?
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Http<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    username: String,
    password: String,
}
async fn login(State(web): State<Web>, Json(data): Json<Login>) -> Http<Response> {
    let token = web
        .sessions
        .login(data.username, data.password)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    Ok((
        [(header::SET_COOKIE, web.cookie(&token, 86400))],
        Json(serde_json::json!({"ok":true})),
    )
        .into_response())
}
async fn profile(State(web): State<Web>, h: HeaderMap) -> Http<Json<serde_json::Value>> {
    let (_, username, zone) = web.user(&h).await?;
    let repo = web.sessions.repo.clone();
    let tag = blocking(move || repo.latest_release()).await.ok().flatten();
    let release = releases::display(env!("CARGO_PKG_VERSION"), tag.as_deref());
    Ok(Json(
        serde_json::json!({"release":release,"username":username,"timeZone":zone,"session":hash(&web.digest(&h)?)}),
    ))
}
async fn logout(State(web): State<Web>, h: HeaderMap) -> Http<Response> {
    let digest = web.digest(&h)?;
    let sessions = web.sessions.clone();
    blocking(move || sessions.logout(&digest)).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, web.cookie("", 0))],
    )
        .into_response())
}

use crate::library::{Command, Conflict, Library};
async fn library(State(web): State<Web>, h: HeaderMap) -> Http<Json<serde_json::Value>> {
    let user = web.user(&h).await?.0;
    let service = Library(blocking(move || web.sessions.repo.for_user(user)).await?);
    blocking(move || service.snapshot()).await.map(Json)
}
async fn change(
    State(web): State<Web>,
    h: HeaderMap,
    Json(command): Json<Command>,
) -> Http<Json<serde_json::Value>> {
    let user = web.user(&h).await?.0;
    let service = Library(blocking(move || web.sessions.repo.for_user(user)).await?);
    tokio::task::spawn_blocking(move || service.execute(command))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .map_err(|e| {
            if e.is::<Conflict>() {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            }
        })
}

async fn upload(
    State(web): State<Web>,
    h: HeaderMap,
    mut data: axum::extract::Multipart,
) -> Http<Json<serde_json::Value>> {
    let user = web.user(&h).await?.0;
    let repo = blocking(move || web.sessions.repo.for_user(user)).await?;
    let field = data
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
        .filter(|f| f.name() == Some("file"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let mime = field.content_type().map(str::to_string);
    let bytes = field
        .bytes()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
        .to_vec();
    tokio::task::spawn_blocking(move || crate::images::upload(&repo, bytes, mime.as_deref()))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)
}
async fn image(
    State(web): State<Web>,
    h: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Http<Response> {
    let user = web.user(&h).await?.0;
    let repo = blocking(move || web.sessions.repo.for_user(user)).await?;
    let (mime, bytes) = blocking(move || crate::images::read(&repo, id))
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    Ok(([(header::CONTENT_TYPE, mime)], bytes).into_response())
}
