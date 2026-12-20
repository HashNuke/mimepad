use super::*;
use crate::spaces::{Action, Spaces};
use axum::extract::Path;
use serde_json::Value;

async fn run(f: impl FnOnce() -> anyhow::Result<Value> + Send + 'static) -> Http<Json<Value>> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .map_err(|e| {
            if e.downcast_ref::<rusqlite::Error>()
                .and_then(|e| e.sqlite_error_code())
                == Some(rusqlite::ErrorCode::ConstraintViolation)
            {
                StatusCode::CONFLICT
            } else {
                StatusCode::NOT_FOUND
            }
        })
}

pub(super) async fn list(State(web): State<Web>, h: HeaderMap) -> Http<Json<Value>> {
    let actor = web.user(&h).await?.0;
    run(move || Spaces(&web.sessions.repo, actor).list()).await
}

pub(super) async fn details(
    State(web): State<Web>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> Http<Json<Value>> {
    let actor = web.user(&h).await.map_err(|_| StatusCode::NOT_FOUND)?.0;
    run(move || Spaces(&web.sessions.repo, actor).details(id)).await
}

pub(super) async fn apply(
    State(web): State<Web>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(action): Json<Action>,
) -> Http<Json<Value>> {
    let actor = web.user(&h).await.map_err(|_| StatusCode::NOT_FOUND)?.0;
    run(move || Spaces(&web.sessions.repo, actor).apply(id, action)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Link {
    token: String,
}
pub(super) async fn preview(State(web): State<Web>, Json(link): Json<Link>) -> Http<Json<Value>> {
    if !web.sessions.enabled {
        return Err(StatusCode::NOT_FOUND);
    }
    run(move || crate::spaces::preview(&web.sessions.repo, &link.token)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Registration {
    token: String,
    username: String,
    password: String,
}
pub(super) async fn register(
    State(web): State<Web>,
    Json(data): Json<Registration>,
) -> Http<Response> {
    let Registration {
        token,
        username,
        password,
    } = data;
    let session = web
        .sessions
        .register(token, username, password)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    Ok((
        [(header::SET_COOKIE, web.cookie(&session, 86400))],
        Json(serde_json::json!({"ok":true})),
    )
        .into_response())
}
