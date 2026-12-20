use super::{Http, Web, blocking, service::Sessions};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use serde_json::{Value, json};

pub(super) async fn list(State(web): State<Web>, headers: HeaderMap) -> Http<Json<Value>> {
    let (actor, _, _) = web.user(&headers).await?;
    let result = blocking(move || {
        web.sessions
            .connections(actor, &web.endpoint, web.client.as_deref())
    })
    .await?;
    Ok(Json(result))
}

pub(super) async fn revoke(
    State(web): State<Web>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Http<StatusCode> {
    let (actor, _, _) = web.user(&headers).await?;
    if blocking(move || {
        web.sessions
            .revoke_connection(actor, &id, &web.endpoint, web.client.as_deref())
    })
    .await?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

impl Sessions {
    fn connections(
        &self,
        actor: i64,
        endpoint: &str,
        client: Option<&str>,
    ) -> anyhow::Result<Value> {
        Ok(json!({"endpoint":endpoint,"grants":self.repo.connections(actor,endpoint,client)?}))
    }
    fn revoke_connection(
        &self,
        actor: i64,
        id: &str,
        endpoint: &str,
        client: Option<&str>,
    ) -> anyhow::Result<bool> {
        self.repo.delete_connection(actor, id, endpoint, client)
    }
}
