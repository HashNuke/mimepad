mod assets;
pub(crate) use assets::serve as consent_asset;
mod connections;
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
    timers: crate::LockTimes,
    endpoint: String,
    client: Option<String>,
    sessions: Sessions,
    origin: String,
    host: String,
    secure: bool,
}

type Http<T> = Result<T, StatusCode>;

pub fn router(
    repo: Arc<Repository>,
    resource: &url::Url,
    oauth: &crate::auth::OAuth,
    timers: crate::LockTimes,
) -> Router {
    let web = Web {
        timers,
        endpoint: oauth.resource.clone(),
        client: oauth.client_metadata_url.clone(),
        sessions: Sessions::new(repo, !oauth.external()),
        origin: resource.origin().ascii_serialization(),
        host: resource[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),
        secure: resource.scheme() == "https",
    };
    Router::new()
        .route("/api/connections", get(connections::list))
        .route(
            "/api/connections/{id}",
            axum::routing::delete(connections::revoke),
        )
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
        .route(
            "/api/w/{ws}/library",
            get(library)
                .post(change)
                .layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .route(
            "/api/w/{ws}/attachments",
            axum::routing::post(upload)
                .layer(DefaultBodyLimit::max(crate::images::MAX_BYTES + 65536)),
        )
        .route("/api/w/{ws}/attachments/{id}", get(image))
        .route(
            "/api/w/{ws}/secrets",
            axum::routing::post(secret_action).layer(DefaultBodyLimit::max(34 * 1024 * 1024)),
        )
        .route("/api/w/{ws}/{category}/{id}", get(document))
        .route("/notes/{id}", get(page))
        .route("/drawings/{id}", get(page))
        .route("/w/{*path}", get(page))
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
            "{}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={age}{}",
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
        serde_json::json!({"secretTimers":web.timers,"endpoint":web.endpoint,"release":release,"username":username,"timeZone":zone,"session":hash(&web.digest(&h)?)}),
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
type Params = axum::extract::Path<std::collections::HashMap<String, String>>;
fn resource_error(error: anyhow::Error, fallback: StatusCode) -> StatusCode {
    if error.is::<tokio::sync::TryAcquireError>() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }
    if error.is::<Conflict>() {
        return StatusCode::CONFLICT;
    }
    if error.is::<crate::library::policy::Denied>() {
        return StatusCode::NOT_FOUND;
    }
    if let Some(error) = error.downcast_ref::<crate::storage::Error>() {
        use crate::storage::Error;
        return match error {
            Error::Missing => StatusCode::NOT_FOUND,
            Error::Busy => StatusCode::SERVICE_UNAVAILABLE,
            Error::Constraint("duplicate folder") => StatusCode::CONFLICT,
            Error::Constraint(_) => fallback,
            Error::Database => StatusCode::INTERNAL_SERVER_ERROR,
        };
    }
    fallback
}
async fn resource<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
    fallback: StatusCode,
) -> Http<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|e| resource_error(e, fallback))
}
fn private(status: StatusCode) -> StatusCode {
    if status == StatusCode::UNAUTHORIZED {
        StatusCode::NOT_FOUND
    } else {
        status
    }
}
async fn scoped(web: Web, h: HeaderMap, path: &Params) -> Http<crate::notes::Notebook> {
    if let Some(raw) = path.get("ws") {
        let actor = web.user(&h).await.map_err(private)?.0;
        return Ok(web
            .sessions
            .repo
            .workspace(actor, raw.parse().map_err(|_| StatusCode::NOT_FOUND)?));
    }
    let actor = web.user(&h).await?.0;
    blocking(move || web.sessions.repo.for_user(actor)).await
}
async fn document(
    State(web): State<Web>,
    h: HeaderMap,
    path: Params,
) -> Http<Json<serde_json::Value>> {
    let lib = Library(scoped(web, h, &path).await?);
    resource(
        move || lib.read(&path["category"], path["id"].parse()?),
        StatusCode::NOT_FOUND,
    )
    .await
    .map(Json)
}
async fn page(
    State(web): State<Web>,
    h: HeaderMap,
    uri: axum::extract::OriginalUri,
) -> Http<Response> {
    let actor = web.user(&h).await.map_err(private)?.0;
    match resource(
        move || web.sessions.page(actor, uri.path()),
        StatusCode::NOT_FOUND,
    )
    .await?
    {
        Some(url) => Ok(axum::response::Redirect::temporary(&url).into_response()),
        None => Ok(assets::page().await),
    }
}
async fn library(
    axum::extract::Query(mut page): axum::extract::Query<crate::library::Page>,
    State(web): State<Web>,
    h: HeaderMap,
    path: Params,
) -> Http<Json<serde_json::Value>> {
    let service = Library(scoped(web, h, &path).await?);
    let _cancel = page.cancel_on_drop();
    resource(move || service.page(page), StatusCode::NOT_FOUND)
        .await
        .map(Json)
}
async fn change(
    State(web): State<Web>,
    h: HeaderMap,
    path: Params,
    Json(command): Json<Command>,
) -> Http<Json<serde_json::Value>> {
    let service = Library(scoped(web, h, &path).await?);
    resource(move || service.execute(command), StatusCode::BAD_REQUEST)
        .await
        .map(Json)
}

async fn upload(
    State(web): State<Web>,
    h: HeaderMap,
    path: Params,
    mut data: axum::extract::Multipart,
) -> Http<Json<serde_json::Value>> {
    let repo = scoped(web, h, &path).await.map_err(private)?;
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
    resource(
        move || crate::images::upload(&repo, bytes, mime.as_deref()),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await
    .map(Json)
}
async fn image(State(web): State<Web>, h: HeaderMap, path: Params) -> Http<Response> {
    let repo = scoped(web, h, &path).await.map_err(private)?;
    let id = path["id"].parse().map_err(|_| StatusCode::NOT_FOUND)?;
    let (mime, bytes) = resource(
        move || crate::images::read(&repo, id),
        StatusCode::NOT_FOUND,
    )
    .await?;
    Ok(([(header::CONTENT_TYPE, mime)], bytes).into_response())
}

#[test]
fn resource_errors_keep_storage_failures_distinct() {
    use crate::storage::Error;
    for (error, status) in [
        (Error::Missing, StatusCode::NOT_FOUND),
        (Error::Busy, StatusCode::SERVICE_UNAVAILABLE),
        (Error::Database, StatusCode::INTERNAL_SERVER_ERROR),
        (Error::Constraint("constraint"), StatusCode::BAD_REQUEST),
        (Error::Constraint("duplicate folder"), StatusCode::CONFLICT),
    ] {
        assert_eq!(
            resource_error(error.into(), StatusCode::BAD_REQUEST),
            status
        );
    }
    assert_eq!(
        resource_error(
            tokio::sync::TryAcquireError::NoPermits.into(),
            StatusCode::UNPROCESSABLE_ENTITY
        ),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

async fn secret_action(
    State(web): State<Web>,
    h: HeaderMap,
    path: Params,
    Json(mut action): Json<crate::secrets::Request>,
) -> Http<Json<serde_json::Value>> {
    if !h.contains_key("x-mimepad-session") {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let digest = web.digest(&h)?;
    let (actor, name, _) = web.user(&h).await?;
    let workspace = path
        .get("ws")
        .and_then(|ws| ws.parse().ok())
        .ok_or(StatusCode::NOT_FOUND)?;
    let verified = if let crate::secrets::Request::Verify { password, .. } = &mut action {
        web.sessions
            .verify_account(actor, &name, std::mem::take(password))
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    } else {
        false
    };
    let book = web.sessions.repo.workspace(actor, workspace);
    resource(
        move || crate::secrets::execute(&book, &digest, action, verified),
        StatusCode::NOT_FOUND,
    )
    .await
    .map(Json)
}
